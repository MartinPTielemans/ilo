#include "browser_core/page_text.h"

#include <algorithm>
#include <string_view>
#include <utility>

#include "base/containers/flat_map.h"
#include "base/functional/bind.h"
#include "base/strings/string_util.h"
#include "base/task/single_thread_task_runner.h"
#include "base/time/time.h"
#include "browser_core/agent_page.h"
#include "browser_core/host.h"
#include "browser_core/tab.h"
#include "content/public/browser/render_frame_host.h"
#include "content/public/browser/web_contents.h"
#include "ui/accessibility/ax_enums.mojom.h"
#include "ui/accessibility/ax_mode.h"
#include "ui/accessibility/ax_node_data.h"
#include "ui/accessibility/ax_tree_update.h"

namespace browser_core {

namespace {

constexpr size_t kMaxNodes = 20000;
constexpr base::TimeDelta kSnapshotTimeout = base::Seconds(5);
constexpr base::TimeDelta kLoadTimeout = base::Seconds(15);

std::set<std::string, std::less<>> ReadableUrls(content::WebContents& contents) {
  std::set<std::string, std::less<>> readable;
  std::set<std::string, std::less<>> refused;
  contents.GetPrimaryMainFrame()->ForEachRenderFrameHostWithAction(
      [&](content::RenderFrameHost* frame) {
        std::string url = frame->GetLastCommittedURL().spec();
        if (!IsWebFrame(frame)) {
          refused.insert(std::move(url));
          frame->ForEachRenderFrameHost([&refused](content::RenderFrameHost* inner) {
            refused.insert(inner->GetLastCommittedURL().spec());
          });
          return content::RenderFrameHost::FrameIterationAction::kSkipChildren;
        }
        readable.insert(std::move(url));
        return content::RenderFrameHost::FrameIterationAction::kContinue;
      });
  for (const std::string& url : refused) {
    readable.erase(url);
  }
  return readable;
}

void Report(bc_id tab, uint64_t request, std::optional<std::string> text) {
  if (Host().tab_text) {
    Host().tab_text(Host().context, tab, request, text ? text->c_str() : nullptr);
  }
}

}

PageText::PageText(content::WebContents* contents)
    : content::WebContentsObserver(contents),
      content::WebContentsUserData<PageText>(*contents),
      tab_(Tab::IdOf(contents)) {}

PageText::~PageText() = default;

void PageText::Read(uint64_t request, base::ScopedClosureRunner lift) {
  lifts_[request] = std::move(lift);
  if (!Tab::Loaded(tab_)) {
    Answer(request, std::nullopt);
    return;
  }
  waiting_.push_back(request);
  if (!GetWebContents().IsLoading()) {
    Snapshot();
  } else if (!give_up_.IsRunning()) {
    give_up_.Start(FROM_HERE, kLoadTimeout, this, &PageText::Snapshot);
  }
}

void PageText::Snapshot() {
  give_up_.Stop();
  for (uint64_t request : std::exchange(waiting_, {})) {
    asked_.insert(request);
    GetWebContents().RequestAXTreeSnapshot(
        base::BindOnce(&PageText::Snapshotted, weak_factory_.GetWeakPtr(), request),
        ui::kAXModeWebContentsOnly, kMaxNodes, kSnapshotTimeout,
        content::WebContents::AXTreeSnapshotPolicy::kAll);
  }
}

void PageText::Snapshotted(uint64_t request, ui::AXTreeUpdate& update) {
  asked_.erase(request);
  Answer(request, TextOf(update, ReadableUrls(GetWebContents())));
}

void PageText::Answer(uint64_t request, std::optional<std::string> text) {
  lifts_.erase(request);
  base::SingleThreadTaskRunner::GetCurrentDefault()->PostTask(
      FROM_HERE, base::BindOnce(&Report, tab_, request, std::move(text)));
}

void PageText::DidStopLoading() {
  if (!waiting_.empty()) {
    Snapshot();
  }
}

void PageText::WebContentsDestroyed() {
  give_up_.Stop();
  for (uint64_t request : std::exchange(waiting_, {})) {
    Answer(request, std::nullopt);
  }
  for (uint64_t request : std::exchange(asked_, {})) {
    Answer(request, std::nullopt);
  }
}

WEB_CONTENTS_USER_DATA_KEY_IMPL(PageText);

}
