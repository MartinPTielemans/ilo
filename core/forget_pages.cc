#include "browser_core/forget_pages.h"

#include <cstdint>
#include <memory>
#include <utility>
#include <vector>

#include "base/functional/bind.h"
#include "base/logging.h"
#include "base/scoped_observation.h"
#include "base/supports_user_data.h"
#include "base/time/time.h"
#include "base/timer/timer.h"
#include "browser_core/closed_pages.h"
#include "chrome/browser/history/history_service_factory.h"
#include "chrome/browser/profiles/profile.h"
#include "chrome/browser/sessions/tab_restore_service_factory.h"
#include "components/history/core/browser/history_service.h"
#include "components/keep_alive_registry/keep_alive_types.h"
#include "components/keep_alive_registry/scoped_keep_alive.h"
#include "components/keyed_service/core/service_access_type.h"
#include "content/public/browser/browsing_data_filter_builder.h"
#include "content/public/browser/browsing_data_remover.h"

namespace browser_core {

namespace {

constexpr base::TimeDelta kClearLimit = base::Seconds(5);

class WhenClear : public content::BrowsingDataRemover::Observer {
 public:
  WhenClear(content::BrowsingDataRemover* remover, bc_id tab)
      : tab_(tab),
        held_(KeepAliveOrigin::APP_CONTROLLER, KeepAliveRestartOption::DISABLED) {
    observation_.Observe(remover);
    limit_.Start(FROM_HERE, kClearLimit,
                 base::BindOnce(&WhenClear::RanOut, base::Unretained(this)));
  }

  void OnBrowsingDataRemoverDone(uint64_t failed_data_types) override {
    LOG(ERROR) << "browser: tab " << tab_ << " kept nothing";
    delete this;
  }

 private:
  void RanOut() {
    LOG(ERROR) << "browser: tab " << tab_ << " still clearing its cache";
    delete this;
  }

  const bc_id tab_;
  ScopedKeepAlive held_;
  base::OneShotTimer limit_;
  base::ScopedObservation<content::BrowsingDataRemover, content::BrowsingDataRemover::Observer>
      observation_{this};
};

class ProfileClosedPages : public base::SupportsUserData::Data {
 public:
  explicit ProfileClosedPages(sessions::TabRestoreService* service) : pages_(service) {}

  static ClosedPages& For(Profile* profile) {
    static const char kKey = 0;
    auto* held = static_cast<ProfileClosedPages*>(profile->GetUserData(&kKey));
    if (!held) {
      auto made =
          std::make_unique<ProfileClosedPages>(TabRestoreServiceFactory::GetForProfile(profile));
      held = made.get();
      profile->SetUserData(&kKey, std::move(made));
    }
    return held->pages_;
  }

 private:
  ClosedPages pages_;
};

}

void ForgetPages(const PagesToForget& pages, Profile* profile, bc_id tab) {
  if (!profile || profile->IsOffTheRecord()) {
    return;
  }
  ProfileClosedPages::For(profile).Forget(pages.navigations());
  if (pages.pages().empty()) {
    return;
  }
  if (history::HistoryService* history =
          HistoryServiceFactory::GetForProfile(profile, ServiceAccessType::EXPLICIT_ACCESS)) {
    history->DeleteURLs(std::vector<GURL>(pages.pages().begin(), pages.pages().end()));
  }
  auto filter =
      content::BrowsingDataFilterBuilder::Create(content::BrowsingDataFilterBuilder::Mode::kDelete);
  for (const url::Origin& origin : pages.origins()) {
    filter->AddOrigin(origin);
  }
  using Remover = content::BrowsingDataRemover;
  Remover* remover = profile->GetBrowsingDataRemover();
  remover->RemoveWithFilterAndReply(base::Time(), base::Time::Max(), Remover::DATA_TYPE_CACHE,
                                    Remover::ORIGIN_TYPE_UNPROTECTED_WEB, std::move(filter),
                                    new WhenClear(remover, tab));
}

}
