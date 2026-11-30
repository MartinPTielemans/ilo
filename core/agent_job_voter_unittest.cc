#include "browser_core/agent_job_voter.h"

#include <cstdint>
#include <memory>
#include <optional>
#include <string>
#include <utility>

#include "base/functional/callback_helpers.h"
#include "base/memory/raw_ptr.h"
#include "base/process/process.h"
#include "base/test/bind.h"
#include "browser_core/agent_reply_limit.h"
#include "components/performance_manager/graph/frame_node_impl.h"
#include "components/performance_manager/graph/page_node_impl.h"
#include "components/performance_manager/graph/process_node_impl.h"
#include "components/performance_manager/test_support/graph_test_harness.h"
#include "components/performance_manager/test_support/mock_graphs.h"
#include "testing/gtest/include/gtest/gtest.h"

namespace browser_core {
namespace {

using performance_manager::GraphTestHarness;
using performance_manager::MockSinglePageInSingleProcessGraph;
using performance_manager::execution_context_priority::PriorityVoter;
using performance_manager::execution_context_priority::PriorityVotingSystem;
using performance_manager::execution_context_priority::Vote;
using performance_manager::execution_context_priority::VotingChannel;
using Priority = base::Process::Priority;

class OtherVoter : public PriorityVoter {
 public:
  explicit OtherVoter(raw_ptr<VotingChannel>* channel) { *channel = &channel_; }

  void InitializeOnGraph(performance_manager::Graph* graph, VotingChannel channel) override {
    channel_ = std::move(channel);
  }
  void TearDownOnGraph(performance_manager::Graph* graph) override { channel_.Reset(); }

 private:
  VotingChannel channel_;
};

class AgentJobVoterTest : public GraphTestHarness {
 public:
  void SetUp() override {
    GraphTestHarness::SetUp();
    auto* voting = graph()->PassToGraph(std::make_unique<PriorityVotingSystem>());
    voting->AddPriorityVoter<AgentJobVoter>();
    voting->AddPriorityVoter<OtherVoter>(&other_);
    voter_ = AgentJobVoter::Get();
    ASSERT_TRUE(voter_);
  }

  void TearDown() override {
    voter_ = nullptr;
    other_ = nullptr;
    GraphTestHarness::TearDown();
    TearDownAndDestroyGraph();
    EXPECT_FALSE(AgentJobVoter::Get());
  }

 protected:
  raw_ptr<AgentJobVoter> voter_ = nullptr;
  raw_ptr<VotingChannel> other_ = nullptr;
};

TEST_F(AgentJobVoterTest, AJobLiftsItsPagesProcessUntilItEnds) {
  MockSinglePageInSingleProcessGraph tab(graph());
  EXPECT_EQ(tab.process->GetPriority(), Priority::kBestEffort);

  voter_->JobStarted(tab.page.get());
  EXPECT_EQ(tab.process->GetPriority(), Priority::kUserVisible);
  EXPECT_EQ(tab.frame->GetPriorityAndReason().reason(), AgentJobVoter::kReason);

  voter_->JobEnded(tab.page.get());
  EXPECT_EQ(tab.process->GetPriority(), Priority::kBestEffort);
}

TEST_F(AgentJobVoterTest, EachJobLiftsAndEndsOnce) {
  MockSinglePageInSingleProcessGraph tab(graph());

  voter_->JobEnded(tab.page.get());
  EXPECT_EQ(tab.process->GetPriority(), Priority::kBestEffort);

  voter_->JobStarted(tab.page.get());
  voter_->JobEnded(tab.page.get());
  EXPECT_EQ(tab.process->GetPriority(), Priority::kBestEffort);
  voter_->JobEnded(tab.page.get());

  voter_->JobStarted(tab.page.get());
  EXPECT_EQ(tab.process->GetPriority(), Priority::kUserVisible);
  voter_->JobEnded(tab.page.get());
  EXPECT_EQ(tab.process->GetPriority(), Priority::kBestEffort);
}

TEST_F(AgentJobVoterTest, AReadsCallGivesAndTakesBesideAnAct) {
  MockSinglePageInSingleProcessGraph tab(graph());

  voter_->JobStarted(tab.page.get());
  EXPECT_EQ(tab.process->GetPriority(), Priority::kUserVisible);
  voter_->JobEnded(tab.page.get());
  EXPECT_EQ(tab.process->GetPriority(), Priority::kBestEffort);

  voter_->JobStarted(tab.page.get());
  voter_->JobStarted(tab.page.get());
  voter_->JobEnded(tab.page.get());
  EXPECT_EQ(tab.process->GetPriority(), Priority::kUserVisible)
      << "the first answer took the vote from the call still under way";
  voter_->JobEnded(tab.page.get());
  EXPECT_EQ(tab.process->GetPriority(), Priority::kBestEffort);
}

TEST_F(AgentJobVoterTest, ACallEndedAtALimitTakesItsVote) {
  MockSinglePageInSingleProcessGraph tab(graph());
  base::ScopedClosureRunner read = AgentJobVoter::Lift(tab.page->GetWeakPtr());
  base::ScopedClosureRunner act = AgentJobVoter::Lift(tab.page->GetWeakPtr());
  AgentReplyLimit limit(base::BindLambdaForTesting(
      [&act](std::string, std::optional<std::string>) { act.RunAndReset(); }));
  limit.Started();
  limit.Sent();
  AdvanceClock(AgentReplyLimit::kLimit);
  EXPECT_FALSE(act) << "the limit didn't end the call";
  EXPECT_EQ(tab.process->GetPriority(), Priority::kUserVisible);

  read = base::ScopedClosureRunner();
  EXPECT_EQ(tab.process->GetPriority(), Priority::kBestEffort);
}

TEST_F(AgentJobVoterTest, NeverLowersAProcessTheUserSees) {
  MockSinglePageInSingleProcessGraph tab(graph());
  auto users_page = CreateNode<performance_manager::PageNodeImpl>();
  auto users_frame = CreateFrameNodeAutoId(tab.process.get(), users_page.get());
  other_->SetVote(users_frame.get(), Vote(Priority::kUserBlocking, "visible"));
  EXPECT_EQ(tab.process->GetPriority(), Priority::kUserBlocking);

  voter_->JobStarted(tab.page.get());
  EXPECT_EQ(tab.process->GetPriority(), Priority::kUserBlocking);
  voter_->JobEnded(tab.page.get());
  EXPECT_EQ(tab.process->GetPriority(), Priority::kUserBlocking);

  other_->SetVote(users_frame.get(), std::nullopt);
}

TEST_F(AgentJobVoterTest, AProcessSwapMovesTheLift) {
  MockSinglePageInSingleProcessGraph tab(graph());
  voter_->JobStarted(tab.page.get());

  auto next_process = CreateRendererProcessNode();
  auto next_frame = CreateSpeculativeFrameNodeAutoId(next_process.get(), tab.page.get());
  EXPECT_EQ(next_process->GetPriority(), Priority::kUserVisible);
  EXPECT_EQ(tab.process->GetPriority(), Priority::kUserVisible);

  tab.frame.reset();
  EXPECT_EQ(tab.process->GetPriority(), Priority::kBestEffort);
  EXPECT_EQ(next_process->GetPriority(), Priority::kUserVisible);

  voter_->JobEnded(tab.page.get());
  EXPECT_EQ(next_process->GetPriority(), Priority::kBestEffort);
}

TEST_F(AgentJobVoterTest, ACrashedRenderersReplacementIsLifted) {
  MockSinglePageInSingleProcessGraph tab(graph());
  voter_->JobStarted(tab.page.get());

  tab.frame.reset();
  tab.process.reset();

  auto next_process = CreateRendererProcessNode();
  auto next_frame = CreateFrameNodeAutoId(next_process.get(), tab.page.get());
  EXPECT_EQ(next_process->GetPriority(), Priority::kUserVisible);

  voter_->JobEnded(tab.page.get());
  EXPECT_EQ(next_process->GetPriority(), Priority::kBestEffort);
}

TEST_F(AgentJobVoterTest, ATabClosedMidJobTakesItsVote) {
  MockSinglePageInSingleProcessGraph tab(graph());
  voter_->JobStarted(tab.page.get());
  voter_->JobStarted(tab.page.get());

  tab.frame.reset();
  tab.page.reset();
  EXPECT_EQ(tab.process->GetPriority(), Priority::kBestEffort);

  auto next_page = CreateNode<performance_manager::PageNodeImpl>();
  auto next_frame = CreateFrameNodeAutoId(tab.process.get(), next_page.get());
  EXPECT_EQ(tab.process->GetPriority(), Priority::kBestEffort);
  voter_->JobStarted(next_page.get());
  EXPECT_EQ(tab.process->GetPriority(), Priority::kUserVisible);
  voter_->JobEnded(next_page.get());
}

base::WeakPtr<const performance_manager::PageNode> PageOf(
    const performance_manager::PageNodeImpl* page) {
  return static_cast<const performance_manager::PageNode*>(page)->GetWeakPtr();
}

class UserLoadTest : public AgentJobVoterTest {
 public:
  void SetUp() override {
    AgentJobVoterTest::SetUp();
    job_ = std::make_unique<MockSinglePageInSingleProcessGraph>(graph());
    users_ = std::make_unique<MockSinglePageInSingleProcessGraph>(graph());
    voter_->JobStarted(job_->page.get());
  }

  void TearDown() override {
    if (job_->page.get()) {
      voter_->JobEnded(job_->page.get());
    }
    users_.reset();
    job_.reset();
    AgentJobVoterTest::TearDown();
  }

 protected:
  bool JobLifted() const { return job_->process->GetPriority() == Priority::kUserVisible; }

  void StartShown(UserLoad& load, int64_t navigation = 1) {
    load.Started(navigation, PageOf(users_->page.get()), true, false);
  }

  std::unique_ptr<MockSinglePageInSingleProcessGraph> job_;
  std::unique_ptr<MockSinglePageInSingleProcessGraph> users_;
};

TEST_F(UserLoadTest, ALoadTheUserSeesTakesTheVoteUntilItPaints) {
  UserLoad load;
  EXPECT_TRUE(JobLifted());

  StartShown(load);
  EXPECT_TRUE(load.counts());
  EXPECT_EQ(job_->process->GetPriority(), Priority::kBestEffort);

  load.Painted();
  EXPECT_FALSE(load.counts());
  EXPECT_TRUE(JobLifted());
}

TEST_F(UserLoadTest, TheLoadEndsAsItStops) {
  UserLoad load;
  StartShown(load);
  load.Stopped();
  EXPECT_TRUE(JobLifted());
}

TEST_F(UserLoadTest, ANavigationThatCommitsNothingEndsTheLoad) {
  UserLoad load;
  StartShown(load, 1);
  load.Finished(1, true);
  EXPECT_FALSE(JobLifted());
  load.Painted();

  StartShown(load, 2);
  load.Finished(2, false);
  EXPECT_TRUE(JobLifted());
}

TEST_F(UserLoadTest, AReplacedNavigationDoesntEndTheNextOnesLoad) {
  UserLoad load;
  StartShown(load, 1);
  StartShown(load, 2);
  load.Finished(1, false);
  EXPECT_TRUE(load.counts());
  EXPECT_FALSE(JobLifted());

  load.Finished(2, false);
  EXPECT_TRUE(JobLifted());
}

TEST_F(UserLoadTest, ATabClosedMidLoadEndsIt) {
  {
    UserLoad load;
    StartShown(load);
    load.Closed();
    EXPECT_TRUE(JobLifted());
  }
  {
    UserLoad load;
    StartShown(load);
  }
  EXPECT_TRUE(JobLifted());

  UserLoad load;
  StartShown(load);
  EXPECT_FALSE(JobLifted());
  users_->frame.reset();
  users_->page.reset();
  EXPECT_TRUE(JobLifted());
  load.Painted();
  EXPECT_TRUE(JobLifted());
}

TEST_F(UserLoadTest, ABackgroundTabsLoadDoesntCount) {
  UserLoad load;
  for (int navigation = 1; navigation <= 3; ++navigation) {
    load.Started(navigation, PageOf(users_->page.get()), false, false);
    EXPECT_FALSE(load.counts());
    EXPECT_TRUE(JobLifted());
    load.Painted();
  }
}

TEST_F(UserLoadTest, ALoadCountsWhileItsTabIsShown) {
  UserLoad load;
  load.Started(1, PageOf(users_->page.get()), false, false);
  EXPECT_TRUE(JobLifted());

  load.Shown(true, false);
  EXPECT_FALSE(JobLifted());

  load.Shown(false, false);
  EXPECT_TRUE(JobLifted());

  load.Shown(true, false);
  load.Painted();
  EXPECT_TRUE(JobLifted());

  load.Shown(false, false);
  load.Shown(true, false);
  EXPECT_TRUE(JobLifted());
}

TEST_F(UserLoadTest, ATabMadeMidLoadCountsThatLoadOnceShown) {
  UserLoad load;
  load.Joined(PageOf(users_->page.get()), false, false);
  EXPECT_FALSE(load.counts());
  EXPECT_TRUE(JobLifted());

  load.Shown(true, false);
  EXPECT_TRUE(load.counts());
  EXPECT_FALSE(JobLifted());

  load.Finished(7, true);
  EXPECT_FALSE(JobLifted());
  load.Painted();
  EXPECT_TRUE(JobLifted());
}

TEST_F(UserLoadTest, AJoinedLoadEndsOnItsFirstFinishWithoutACommit) {
  UserLoad load;
  load.Joined(PageOf(users_->page.get()), true, false);
  EXPECT_FALSE(JobLifted());
  load.Finished(9, false);
  EXPECT_FALSE(load.counts());
  EXPECT_TRUE(JobLifted());

  load.Joined(PageOf(users_->page.get()), true, false);
  StartShown(load, 12);
  load.Finished(11, false);
  EXPECT_FALSE(JobLifted());
  load.Finished(12, false);
  EXPECT_TRUE(JobLifted());

  load.Joined(PageOf(users_->page.get()), true, false);
  load.Stopped();
  EXPECT_TRUE(JobLifted());
}

TEST_F(UserLoadTest, AnAgentsTabMadeMidLoadNeverCounts) {
  UserLoad load;
  load.Joined(PageOf(users_->page.get()), false, false);
  load.Shown(true, true);
  EXPECT_FALSE(load.counts());
  EXPECT_TRUE(JobLifted());
  load.Painted();
  EXPECT_TRUE(JobLifted());
}

TEST_F(UserLoadTest, AnAgentsTabCountsOnlyOnceTheUserHasIt) {
  UserLoad load;
  load.Started(1, PageOf(users_->page.get()), true, true);
  EXPECT_FALSE(load.counts());
  EXPECT_TRUE(JobLifted());
  load.Painted();

  load.Started(2, PageOf(users_->page.get()), true, false);
  EXPECT_FALSE(JobLifted());
  load.Painted();
  EXPECT_TRUE(JobLifted());
}

TEST_F(UserLoadTest, TheVoteComesBackWhenEveryLoadHasEnded) {
  MockSinglePageInSingleProcessGraph other(graph());
  UserLoad first;
  UserLoad second;
  StartShown(first);
  second.Started(1, PageOf(other.page.get()), true, false);

  first.Painted();
  EXPECT_FALSE(JobLifted());
  second.Painted();
  EXPECT_TRUE(JobLifted());
}

TEST_F(UserLoadTest, AJobStartingOrEndingMidLoadFollowsTheCount) {
  MockSinglePageInSingleProcessGraph next(graph());
  UserLoad load;
  StartShown(load);

  voter_->JobStarted(next.page.get());
  EXPECT_EQ(next.process->GetPriority(), Priority::kBestEffort);
  voter_->JobEnded(job_->page.get());

  load.Painted();
  EXPECT_EQ(next.process->GetPriority(), Priority::kUserVisible);
  EXPECT_EQ(job_->process->GetPriority(), Priority::kBestEffort);

  voter_->JobEnded(next.page.get());
}

TEST_F(UserLoadTest, AJobsTabClosedMidLoadGetsNoVoteBack) {
  UserLoad load;
  StartShown(load);
  job_->frame.reset();
  job_->page.reset();
  load.Painted();
  EXPECT_EQ(job_->process->GetPriority(), Priority::kBestEffort);
}

}
}
