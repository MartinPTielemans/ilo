#ifndef BROWSER_CORE_FIND_H_
#define BROWSER_CORE_FIND_H_

#include <optional>
#include <string>

#include "base/memory/weak_ptr.h"
#include "base/scoped_observation.h"
#include "components/find_in_page/find_result_observer.h"
#include "components/find_in_page/find_tab_helper.h"
#include "content/public/browser/web_contents_observer.h"
#include "content/public/browser/web_contents_user_data.h"

namespace browser_core {

class FindInPage : public content::WebContentsObserver,
                   public content::WebContentsUserData<FindInPage>,
                   public find_in_page::FindResultObserver {
 public:
  FindInPage(const FindInPage&) = delete;
  FindInPage& operator=(const FindInPage&) = delete;
  ~FindInPage() override;

  std::u16string Open();
  void Find(std::u16string text, bool forward);
  void Close();

 private:
  friend class content::WebContentsUserData<FindInPage>;

  explicit FindInPage(content::WebContents* contents);

  find_in_page::FindTabHelper* helper();
  std::u16string SelectedText();

  void DidStartNavigation(content::NavigationHandle* navigation) override;
  void NavigationEntryCommitted(const content::LoadCommittedDetails& details) override;
  void DidFinishNavigation(content::NavigationHandle* navigation) override;

  void OnFindResultAvailable(content::WebContents* contents) override;
  void OnFindEmptyText(content::WebContents* contents) override;
  void OnFindTabHelperDestroyed(find_in_page::FindTabHelper* helper) override;

  void Changed();
  void Report();

  std::u16string text_;
  bool typed_ = false;
  std::optional<bool> open_at_navigation_;
  int reported_matches_ = -1;
  int reported_selected_ = 0;
  bool report_posted_ = false;
  base::ScopedObservation<find_in_page::FindTabHelper, find_in_page::FindResultObserver>
      observation_{this};
  base::WeakPtrFactory<FindInPage> weak_factory_{this};

  WEB_CONTENTS_USER_DATA_KEY_DECL();
};

}

#endif
