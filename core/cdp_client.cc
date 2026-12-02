#include "browser_core/cdp_client.h"

#include <optional>
#include <string_view>
#include <utility>
#include <vector>

#include "base/functional/bind.h"
#include "content/public/browser/devtools_agent_host.h"
#include "content/public/browser/host_zoom_map.h"
#include "content/public/browser/web_contents.h"
#include "third_party/blink/public/common/page/page_zoom.h"

namespace browser_core {

double PageZoom(content::WebContents& contents) {
  return blink::ZoomLevelToZoomFactor(content::HostZoomMap::GetZoomLevel(&contents));
}

CdpClient::CdpClient(content::WebContents& contents) : contents_(contents) {}

CdpClient::~CdpClient() {
  Detach();
}

void CdpClient::SetEventCallback(Event event) {
  event_ = std::move(event);
}

void CdpClient::SetClosedCallback(base::RepeatingClosure closed) {
  closed_ = std::move(closed);
}

bool CdpClient::Attach() {
  if (agent_host_) {
    return true;
  }
  scoped_refptr<content::DevToolsAgentHost> host =
      content::DevToolsAgentHost::GetOrCreateFor(&*contents_);
  if (!host || !host->AttachClient(this)) {
    return false;
  }
  agent_host_ = std::move(host);
  return true;
}

void CdpClient::Detach() {
  responses_.clear();
  if (scoped_refptr<content::DevToolsAgentHost> host = std::move(agent_host_)) {
    host->DetachClient(this);
  }
}

void CdpClient::DropReplies() {
  responses_.clear();
}

void CdpClient::FailAll() {
  base::flat_map<int, Pending> responses = std::exchange(responses_, {});
  for (auto& [id, pending] : responses) {
    std::move(pending.response).Run(nullptr);
  }
}

void CdpClient::Send(std::string_view method,
                     base::DictValue params,
                     Reply reply,
                     std::string_view session) {
  Call(method, std::move(params),
       base::BindOnce(
           [](Reply reply, const base::DictValue* response) {
             std::move(reply).Run(response ? response->FindDict("result") : nullptr);
           },
           std::move(reply)),
       session);
}

int CdpClient::Call(std::string_view method,
                    base::DictValue params,
                    Response response,
                    std::string_view session) {
  if (!Attach()) {
    std::move(response).Run(nullptr);
    return 0;
  }
  const int id = next_command_++;
  std::optional<std::string> json = CdpCommand(id, method, std::move(params), session);
  if (!json) {
    std::move(response).Run(nullptr);
    return 0;
  }
  responses_[id] = {std::string(session), std::move(response)};
  agent_host_->DispatchProtocolMessage(this, base::as_byte_span(*json));
  return id;
}

void CdpClient::FailSession(std::string_view session) {
  std::vector<int> owed;
  for (const auto& [id, pending] : responses_) {
    if (pending.session == session) {
      owed.push_back(id);
    }
  }
  for (int id : owed) {
    auto pending = responses_.find(id);
    if (pending == responses_.end()) {
      continue;
    }
    Response run = std::move(pending->second.response);
    responses_.erase(pending);
    std::move(run).Run(nullptr);
  }
}

void CdpClient::DispatchProtocolMessage(content::DevToolsAgentHost* agent_host,
                                        base::span<const uint8_t> message) {
  std::optional<base::DictValue> dict = CdpParse(message);
  const std::optional<int> id =
      dict ? dict->FindInt("id")
           : CdpReplyId(std::string_view(reinterpret_cast<const char*>(message.data()),
                                         message.size()));
  if (id) {
    auto pending = responses_.find(*id);
    if (pending == responses_.end()) {
      return;
    }
    Response run = std::move(pending->second.response);
    responses_.erase(pending);
    std::move(run).Run(dict ? &*dict : nullptr);
    return;
  }
  if (!dict) {
    return;
  }
  const std::string* method = dict->FindString("method");
  const base::DictValue* params = dict->FindDict("params");
  if (!method || !params || !event_) {
    return;
  }
  const std::string* session = dict->FindString("sessionId");
  event_.Run(*method, *params, session ? *session : std::string());
}

void CdpClient::AgentHostClosed(content::DevToolsAgentHost* agent_host) {
  agent_host_ = nullptr;
  base::flat_map<int, Pending> responses = std::exchange(responses_, {});
  if (closed_) {
    closed_.Run();
  }
  for (auto& [id, pending] : responses) {
    std::move(pending.response).Run(nullptr);
  }
}

}
