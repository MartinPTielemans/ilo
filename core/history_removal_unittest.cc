#include "browser_core/history_removal.h"

#include <memory>
#include <optional>
#include <set>
#include <utility>
#include <vector>

#include "base/files/scoped_temp_dir.h"
#include "base/functional/bind.h"
#include "base/functional/callback.h"
#include "base/memory/scoped_refptr.h"
#include "base/run_loop.h"
#include "base/scoped_observation.h"
#include "base/task/cancelable_task_tracker.h"
#include "base/test/bind.h"
#include "base/test/task_environment.h"
#include "base/time/time.h"
#include "components/history/core/browser/history_service.h"
#include "components/history/core/browser/history_service_observer.h"
#include "components/history/core/browser/history_types.h"
#include "components/history/core/test/history_service_test_util.h"
#include "components/omnibox/browser/autocomplete_input.h"
#include "components/omnibox/browser/autocomplete_match.h"
#include "components/omnibox/browser/autocomplete_provider_listener.h"
#include "components/omnibox/browser/fake_autocomplete_provider_client.h"
#include "components/omnibox/browser/history_quick_provider.h"
#include "components/omnibox/browser/in_memory_url_index.h"
#include "components/omnibox/browser/test_scheme_classifier.h"
#include "testing/gtest/include/gtest/gtest.h"
#include "third_party/metrics_proto/omnibox_event.pb.h"
#include "url/gurl.h"

namespace browser_core {
namespace {

constexpr char kPage[] = "http://example.com/removal-page";
constexpr char kOnce[] = "http://example.com/once";

class HistoryRemovalTest : public testing::Test,
                           public AutocompleteProviderListener,
                           public history::HistoryServiceObserver {
 protected:
  void SetUp() override {
    ASSERT_TRUE(dir_.CreateUniqueTempDir());
    client_ = std::make_unique<FakeAutocompleteProviderClient>();
    client_->set_history_service(history::CreateHistoryService(dir_.GetPath(), true));
    ASSERT_NE(history(), nullptr);
    Visit(GURL(kPage), before_, ui::PAGE_TRANSITION_TYPED);
    for (base::Time time : yesterday_) {
      Visit(GURL(kPage), time, ui::PAGE_TRANSITION_LINK);
    }
    Visit(GURL(kOnce), yesterday_[0], ui::PAGE_TRANSITION_LINK);
    history()->SetPageTitle(GURL(kPage), u"Removal page");
    history()->SetPageTitle(GURL(kOnce), u"Once page");
    history::BlockUntilHistoryProcessesPendingRequests(history());
    observation_.Observe(history());
  }

  void TearDown() override {
    observation_.Reset();
    client_.reset();
    task_environment_.RunUntilIdle();
  }

  history::HistoryService* history() { return client_->GetHistoryService(); }

  void Visit(const GURL& url, base::Time time, ui::PageTransition transition) {
    history()->AddPage(url, time, history::ContextID(), 0, GURL(),
                       history::RedirectList(), transition, history::SOURCE_BROWSED,
                       history::VisitResponseCodeCategory::kNot404,
                       false);
  }

  scoped_refptr<RemovedHistory> RemoveYesterday(const GURL& url) {
    auto removed = base::MakeRefCounted<RemovedHistory>();
    base::RunLoop loop;
    history()->ScheduleDBTask(
        FROM_HERE,
        std::make_unique<KeepHistory>(removed, std::vector<GURL>{url},
                                      std::vector<std::pair<history::KeywordID, std::u16string>>(),
                                      day_, day_ + base::Days(1), true,
                                      loop.QuitClosure()),
        &tracker_);
    loop.Run();
    return removed;
  }

  scoped_refptr<RemovedHistory> ClearYesterday() {
    auto removed = base::MakeRefCounted<RemovedHistory>();
    base::RunLoop loop;
    history()->ScheduleDBTask(
        FROM_HERE,
        std::make_unique<KeepHistory>(removed, day_, day_ + base::Days(1), loop.QuitClosure()),
        &tracker_);
    loop.Run();
    return removed;
  }

  void PutBack(scoped_refptr<RemovedHistory> removed) {
    base::RunLoop loop;
    history()->ScheduleDBTask(
        FROM_HERE, std::make_unique<PutBackHistory>(std::move(removed), loop.QuitClosure()),
        &tracker_);
    loop.Run();
  }

  history::QueryResults List(const std::u16string& text) {
    history::QueryOptions options;
    options.duplicate_policy = history::QueryOptions::REMOVE_DUPLICATES_PER_DAY;
    history::QueryResults listed;
    base::RunLoop loop;
    history()->QueryHistory(text, options,
                            base::BindLambdaForTesting([&](history::QueryResults results) {
                              listed.Swap(&results);
                              loop.Quit();
                            }),
                            &tracker_);
    loop.Run();
    return listed;
  }

  bool ListsYesterday(const history::QueryResults& results, const char* url) {
    for (const history::URLResult& result : results) {
      if (result.url() == GURL(url) && result.visit_time() >= day_ &&
          result.visit_time() < day_ + base::Days(1)) {
        return true;
      }
    }
    return false;
  }

  history::QueryURLAndVisitsResult Visits(const GURL& url) {
    history::QueryURLAndVisitsResult visits;
    base::RunLoop loop;
    history()->QueryURLAndVisits(url, history::VisitQuery404sPolicy::kInclude404s,
                                 base::BindLambdaForTesting(
                                     [&](history::QueryURLAndVisitsResult result) {
                                       visits = std::move(result);
                                       loop.Quit();
                                     }),
                                 &tracker_);
    loop.Run();
    return visits;
  }

  std::optional<AutocompleteMatch> BarMatch(const std::u16string& text, const char* url) {
    auto provider = base::MakeRefCounted<HistoryQuickProvider>(client_.get());
    AutocompleteInput input(text, metrics::OmniboxEventProto::OTHER, TestSchemeClassifier());
    provider->Start(input, false);
    if (!provider->done()) {
      base::RunLoop loop{base::RunLoop::Type::kNestableTasksAllowed};
      quit_ = loop.QuitWhenIdleClosure();
      loop.Run();
    }
    for (const AutocompleteMatch& match : provider->matches()) {
      if (match.destination_url == GURL(url)) {
        return match;
      }
    }
    return std::nullopt;
  }

  void IndexForTheBar() {
    client_->set_in_memory_url_index(std::make_unique<InMemoryURLIndex>(
        nullptr, history(), nullptr, dir_.GetPath(), SchemeSet()));
    client_->GetInMemoryURLIndex()->Init();
    history::BlockUntilHistoryProcessesPendingRequests(history());
    ASSERT_TRUE(client_->GetInMemoryURLIndex()->restored());
  }

  void OnProviderUpdate(bool updated_matches, const AutocompleteProvider* provider) override {
    if (provider->done() && quit_) {
      std::move(quit_).Run();
    }
  }

  void OnHistoryDeletions(history::HistoryService* history,
                          const history::DeletionInfo& info) override {
    deletions_.push_back({info.is_from_expiration(), info.time_range(), info.restrict_urls()});
  }
  void OnURLVisited(history::HistoryService* history,
                    const history::VisitedURLInfo& visited) override {
    visited_.push_back(visited.url_row.url());
  }

  base::test::TaskEnvironment task_environment_;
  base::ScopedTempDir dir_;
  std::unique_ptr<FakeAutocompleteProviderClient> client_;
  base::CancelableTaskTracker tracker_;
  const base::Time day_ = base::Time::Now().LocalMidnight() - base::Days(1);
  const base::Time yesterday_[2] = {day_ + base::Hours(9), day_ + base::Hours(15)};
  const base::Time before_ = day_ - base::Days(1) + base::Hours(10);
  struct Deletion {
    bool from_expiration;
    history::DeletionTimeRange time_range;
    std::optional<std::set<GURL>> restrict_urls;
  };
  std::vector<Deletion> deletions_;
  std::vector<GURL> visited_;
  base::OnceClosure quit_;
  base::ScopedObservation<history::HistoryService, history::HistoryServiceObserver> observation_{
      this};
};

TEST_F(HistoryRemovalTest, ADaysRowLeavesTheListASearchAndTheBarAtOnce) {
  IndexForTheBar();
  ASSERT_TRUE(ListsYesterday(List(u""), kPage));
  ASSERT_TRUE(BarMatch(u"once page", kOnce).has_value());

  RemoveYesterday(GURL(kPage));
  RemoveYesterday(GURL(kOnce));

  const history::QueryResults all = List(u"");
  EXPECT_FALSE(ListsYesterday(all, kPage));
  EXPECT_FALSE(ListsYesterday(all, kOnce));
  bool before = false;
  for (const history::URLResult& result : all) {
    before |= result.url() == GURL(kPage) && result.visit_time() == before_;
  }
  EXPECT_TRUE(before) << "the removal took the page's other days too";
  EXPECT_FALSE(ListsYesterday(List(u"removal page"), kPage));
  EXPECT_FALSE(ListsYesterday(List(u"once"), kOnce));
  EXPECT_FALSE(BarMatch(u"once page", kOnce).has_value());
  std::optional<AutocompleteMatch> page = BarMatch(u"removal page", kPage);
  ASSERT_TRUE(page.has_value());
  EXPECT_EQ(page->last_visit, before_);
}

TEST_F(HistoryRemovalTest, TheVisitsAreDeletedInTheRemovalsOwnTask) {
  RemoveYesterday(GURL(kPage));
  history::QueryURLAndVisitsResult now = Visits(GURL(kPage));
  ASSERT_TRUE(now.success);
  ASSERT_EQ(now.visits.size(), 1u);
  EXPECT_EQ(now.visits[0].visit_time, before_);

  observation_.Reset();
  base::RunLoop closed;
  history()->SetOnBackendDestroyTask(closed.QuitClosure());
  client_->set_history_service(nullptr);
  closed.Run();
  client_->set_history_service(history::CreateHistoryService(dir_.GetPath(), true));
  history::QueryURLAndVisitsResult reopened = Visits(GURL(kPage));
  ASSERT_TRUE(reopened.success);
  ASSERT_EQ(reopened.visits.size(), 1u);
  EXPECT_EQ(reopened.visits[0].visit_time, before_);
  EXPECT_FALSE(Visits(GURL(kOnce)).visits.empty()) << "the removal took another page";
}

TEST_F(HistoryRemovalTest, NothingHasARemovedVisitUntilTheUndo) {
  const history::QueryURLAndVisitsResult was = Visits(GURL(kPage));
  ASSERT_TRUE(was.success);
  visited_.clear();

  scoped_refptr<RemovedHistory> removed = RemoveYesterday(GURL(kPage));
  ASSERT_EQ(deletions_.size(), 1u);
  const Deletion& deletion = deletions_[0];
  EXPECT_FALSE(deletion.from_expiration);
  ASSERT_TRUE(deletion.time_range.IsValid());
  EXPECT_EQ(deletion.time_range.begin(), day_);
  EXPECT_EQ(deletion.time_range.end(), day_ + base::Days(1));
  ASSERT_TRUE(deletion.restrict_urls.has_value());
  EXPECT_EQ(*deletion.restrict_urls, std::set<GURL>{GURL(kPage)});
  for (const history::VisitRow& visit : Visits(GURL(kPage)).visits) {
    EXPECT_FALSE(visit.visit_time >= day_ && visit.visit_time < day_ + base::Days(1));
  }
  EXPECT_TRUE(visited_.empty());

  PutBack(removed);
  const history::QueryURLAndVisitsResult back = Visits(GURL(kPage));
  ASSERT_TRUE(back.success);
  ASSERT_EQ(back.visits.size(), was.visits.size());
  for (size_t i = 0; i < was.visits.size(); ++i) {
    EXPECT_EQ(back.visits[i].visit_time, was.visits[i].visit_time);
    EXPECT_TRUE(ui::PageTransitionCoreTypeIs(
        back.visits[i].transition, ui::PageTransitionStripQualifier(was.visits[i].transition)));
  }
  EXPECT_EQ(back.row.visit_count(), was.row.visit_count());
  EXPECT_EQ(back.row.typed_count(), was.row.typed_count());
  EXPECT_EQ(back.row.last_visit(), was.row.last_visit());
  EXPECT_EQ(back.row.title(), was.row.title());
}

TEST_F(HistoryRemovalTest, ClearingASpanTakesEveryPagesVisitsInItAndTheUndoPutsThemBack) {
  const history::QueryURLAndVisitsResult was = Visits(GURL(kPage));
  ASSERT_TRUE(was.success);

  scoped_refptr<RemovedHistory> removed = ClearYesterday();
  EXPECT_EQ(removed->pages.size(), 2u) << "it read other than the span's two pages";
  const history::QueryResults all = List(u"");
  EXPECT_FALSE(ListsYesterday(all, kPage));
  EXPECT_FALSE(ListsYesterday(all, kOnce));
  ASSERT_EQ(deletions_.size(), 1u);
  EXPECT_FALSE(deletions_[0].from_expiration);
  EXPECT_EQ(deletions_[0].time_range.begin(), day_);
  EXPECT_EQ(deletions_[0].time_range.end(), day_ + base::Days(1));
  const history::QueryURLAndVisitsResult left = Visits(GURL(kPage));
  ASSERT_EQ(left.visits.size(), 1u) << "the day before went too";
  EXPECT_EQ(left.visits[0].visit_time, before_);
  EXPECT_TRUE(Visits(GURL(kOnce)).visits.empty());

  PutBack(removed);
  EXPECT_TRUE(ListsYesterday(List(u""), kOnce));
  const history::QueryURLAndVisitsResult back = Visits(GURL(kPage));
  ASSERT_EQ(back.visits.size(), was.visits.size());
  EXPECT_EQ(back.row.visit_count(), was.row.visit_count());
  EXPECT_EQ(back.row.typed_count(), was.row.typed_count());
  EXPECT_EQ(back.row.title(), was.row.title());
}

}
}
