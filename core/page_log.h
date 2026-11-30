#ifndef BROWSER_CORE_PAGE_LOG_H_
#define BROWSER_CORE_PAGE_LOG_H_

#include <stdint.h>

#include <map>
#include <optional>
#include <string>

#include "base/memory/scoped_refptr.h"
#include "base/values.h"
#include "browser_core/page_log_rule.h"
#include "browser_core/public/browser_core.h"
#include "content/public/browser/devtools_agent_host_client.h"
#include "content/public/browser/web_contents_observer.h"
#include "content/public/browser/web_contents_user_data.h"

namespace content {
class DevToolsAgentHost;
}

namespace browser_core {

class PageLog : public content::WebContentsObserver,
                public content::WebContentsUserData<PageLog>,
                public content::DevToolsAgentHostClient {
 public:
  PageLog(const PageLog&) = delete;
  PageLog& operator=(const PageLog&) = delete;
  ~PageLog() override;

  static void SpacesChanged();
  static void DeveloperModeChanged(content::WebContents* contents);
  static std::optional<std::string> For(const std::string& agent, bc_id tab, bool* developer_mode);

 private:
  friend WebContentsUserData;
  PageLog(content::WebContents* contents, std::string agent);

  bool DeveloperModeNow();
  void Follow(bool developer_mode);
  void Attach();
  void Detach();
  int Send(const char* method, base::DictValue params);

  void DidFinishNavigation(content::NavigationHandle* navigation) override;
  void ResourceLoadComplete(content::RenderFrameHost* frame,
                            const content::GlobalRequestID& request_id,
                            const GURL& original_url,
                            const blink::mojom::ResourceLoadInfo& info) override;
  void OnDidAddMessageToConsole(content::RenderFrameHost* frame,
                                blink::mojom::ConsoleMessageLevel level,
                                const std::u16string& message,
                                int32_t line,
                                const std::u16string& source,
                                const std::optional<std::u16string>& stack) override;

  void DispatchProtocolMessage(content::DevToolsAgentHost* agent_host,
                               base::span<const uint8_t> message) override;
  void AgentHostClosed(content::DevToolsAgentHost* agent_host) override;

  const std::string agent_;
  bool kept_ = false;
  page_log::Log log_;
  scoped_refptr<content::DevToolsAgentHost> agent_host_;
  int next_command_ = 1;
  std::map<std::string, page_log::Headers> starting_;
  std::map<int, std::string> bodies_;

  WEB_CONTENTS_USER_DATA_KEY_DECL();
};

}

#endif
