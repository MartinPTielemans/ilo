#ifndef BROWSER_CORE_SUGGEST_H_
#define BROWSER_CORE_SUGGEST_H_

#include <cstdint>
#include <map>
#include <memory>
#include <string>
#include <utility>
#include <vector>

#include "base/functional/callback_forward.h"
#include "base/memory/raw_ptr.h"
#include "base/memory/scoped_refptr.h"
#include "base/memory/weak_ptr.h"
#include "base/scoped_observation.h"
#include "base/task/cancelable_task_tracker.h"
#include "base/time/time.h"
#include "browser_core/history_removal.h"
#include "browser_core/public/browser_core.h"
#include "chrome/browser/profiles/profile_observer.h"
#include "components/omnibox/browser/autocomplete_controller.h"
#include "components/search_engines/template_url_id.h"
#include "url/gurl.h"

class ChromeAutocompleteSchemeClassifier;
class Profile;

namespace browser_core {

class Suggestions : public AutocompleteController::Observer, public ProfileObserver {
 public:
  Suggestions(bc_id window, Profile* profile);
  Suggestions(const Suggestions&) = delete;
  Suggestions& operator=(const Suggestions&) = delete;
  ~Suggestions() override;

  Profile* profile() const { return profile_; }

  void Start(const std::u16string& keyword, const std::u16string& text, bool complete);

  bc_id Remove(const GURL& url);

  bool Restore(bc_id removal);

  bool RemoveAgain(bc_id removal);

  bc_id RemoveVisits(const GURL& url, base::Time begin, base::Time end);

  bc_id ClearVisits(base::Time begin, base::Time end);

 private:
  struct Removal {
    enum class State { kTaking, kTakingThenBack, kOut, kBack };

    Removal();
    Removal(Removal&&);
    Removal& operator=(Removal&&);
    ~Removal();

    GURL url;
    std::vector<GURL> pages;
    std::vector<std::pair<TemplateURLID, std::u16string>> searches;
    base::Time begin;
    base::Time end;
    bool every_page = false;
    scoped_refptr<RemovedHistory> removed;
    State state = State::kTaking;
  };

  static constexpr size_t kKept = 10;

  static bc_id NextRemoval();
  void Hold(bc_id id, Removal removal);
  void TakeOut(bc_id id, const AutocompleteMatch& match);
  base::OnceClosure ListAgain();

  void OnResultChanged(AutocompleteController* controller, bool default_match_changed) override;

  void OnProfileWillBeDestroyed(Profile* profile) override;

  void Changed();
  void Report();

  const bc_id window_;
  const raw_ptr<Profile> profile_;
  std::unique_ptr<ChromeAutocompleteSchemeClassifier> classifier_;
  AutocompleteController controller_;
  std::u16string keyword_;
  std::u16string text_;
  bool report_posted_ = false;
  std::map<bc_id, Removal> removals_;
  base::CancelableTaskTracker history_tasks_;
  base::ScopedObservation<AutocompleteController, AutocompleteController::Observer> observation_{
      this};
  base::ScopedObservation<Profile, ProfileObserver> profile_observation_{this};
  base::WeakPtrFactory<Suggestions> weak_factory_{this};
};

}

#endif
