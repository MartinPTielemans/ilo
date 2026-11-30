#ifndef BROWSER_CORE_PAGE_TEXT_H_
#define BROWSER_CORE_PAGE_TEXT_H_

#include <cstdint>
#include <optional>
#include <set>
#include <string>
#include <vector>

#include "base/containers/flat_map.h"
#include "base/functional/callback_forward.h"
#include "base/functional/callback_helpers.h"
#include "base/memory/weak_ptr.h"
#include "base/timer/timer.h"
#include "browser_core/ax_text.h"
#include "browser_core/public/browser_core.h"
#include "content/public/browser/web_contents_observer.h"
#include "content/public/browser/web_contents_user_data.h"

namespace ui {
struct AXTreeUpdate;
}

namespace browser_core {

class PageText : public content::WebContentsObserver,
                 public content::WebContentsUserData<PageText> {
 public:
  PageText(const PageText&) = delete;
  PageText& operator=(const PageText&) = delete;
  ~PageText() override;

  void Read(uint64_t request, base::ScopedClosureRunner lift);

 private:
  friend class content::WebContentsUserData<PageText>;

  explicit PageText(content::WebContents* contents);

  void Snapshot();
  void Snapshotted(uint64_t request, ui::AXTreeUpdate& update);
  void Answer(uint64_t request, std::optional<std::string> text);

  void DidStopLoading() override;
  void WebContentsDestroyed() override;

  const bc_id tab_;
  std::vector<uint64_t> waiting_;
  std::set<uint64_t> asked_;
  base::OneShotTimer give_up_;
  base::flat_map<uint64_t, base::ScopedClosureRunner> lifts_;
  base::WeakPtrFactory<PageText> weak_factory_{this};

  WEB_CONTENTS_USER_DATA_KEY_DECL();
};

}

#endif
