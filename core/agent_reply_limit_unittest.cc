#include "browser_core/agent_reply_limit.h"

#include <optional>
#include <string>
#include <vector>

#include "base/functional/bind.h"
#include "base/test/task_environment.h"
#include "testing/gtest/include/gtest/gtest.h"

namespace browser_core {
namespace {

constexpr base::TimeDelta kTick = base::Milliseconds(1);

class AgentReplyLimitTest : public testing::Test {
 protected:
  base::test::TaskEnvironment clock_{base::test::TaskEnvironment::TimeSource::MOCK_TIME};
  std::vector<std::string> ended_;
  std::vector<std::optional<std::string>> unstarted_;
  AgentReplyLimit limit_{base::BindRepeating(
      [](AgentReplyLimitTest* test, std::string why, std::optional<std::string> unstarted) {
        test->ended_.push_back(std::move(why));
        test->unstarted_.push_back(std::move(unstarted));
      },
      base::Unretained(this))};
};

TEST_F(AgentReplyLimitTest, AJobInFlightWhenTheDialogShowsEndsWithTheDialogsAnswer) {
  limit_.Started();
  limit_.Sent();
  limit_.DialogShown("an alert");
  ASSERT_EQ(ended_.size(), 1u);
  EXPECT_EQ(ended_[0],
            "The tab's page showed an alert while the action ran. Nothing more can be done on the "
            "tab while it's up, and no tool answers it. close_tab closes the tab, and the dialog "
            "with it.");
  EXPECT_EQ(unstarted_[0],
            "The tab's page showed an alert before this action started, so it wasn't done. Nothing "
            "more can be done on the tab while it's up, and no tool answers it. close_tab closes "
            "the tab, and the dialog with it.");
  EXPECT_FALSE(limit_.counting());
  clock_.FastForwardBy(AgentReplyLimit::kLimit * 2);
  EXPECT_EQ(ended_.size(), 1u);
}

TEST_F(AgentReplyLimitTest, ADialogEndsAJobThatHasSentNothing) {
  limit_.Started();
  EXPECT_FALSE(limit_.counting());
  limit_.DialogShown("a dialog asking whether to leave it");
  ASSERT_EQ(ended_.size(), 1u);
  EXPECT_TRUE(ended_[0].starts_with(
      "The tab's page showed a dialog asking whether to leave it while the action ran."));
  ASSERT_TRUE(unstarted_[0]);
  EXPECT_TRUE(unstarted_[0]->starts_with(
      "The tab's page showed a dialog asking whether to leave it before this action started, so "
      "it wasn't done."));
}

TEST_F(AgentReplyLimitTest, AReplyThatNeverComesEndsAtTheLimit) {
  limit_.Started();
  limit_.Sent();
  EXPECT_TRUE(limit_.counting());
  clock_.FastForwardBy(AgentReplyLimit::kLimit - kTick);
  EXPECT_TRUE(ended_.empty());
  clock_.FastForwardBy(kTick);
  ASSERT_EQ(ended_.size(), 1u);
  EXPECT_EQ(ended_[0],
            "The tab's page didn't answer for 15 s, so the action stopped part way. The page may "
            "be busy or stuck; close_tab closes the tab.");
  EXPECT_EQ(unstarted_[0], std::nullopt);
  EXPECT_FALSE(limit_.counting());
}

TEST_F(AgentReplyLimitTest, EachReplyCountsAgainFromNow) {
  limit_.Started();
  limit_.Sent();
  limit_.Sent();
  clock_.FastForwardBy(AgentReplyLimit::kLimit - kTick);
  limit_.Replied(1);
  clock_.FastForwardBy(AgentReplyLimit::kLimit - kTick);
  EXPECT_TRUE(ended_.empty());
  clock_.FastForwardBy(kTick);
  EXPECT_EQ(ended_.size(), 1u);
}

TEST_F(AgentReplyLimitTest, ItCountsOnlyWhileAJobWaitsOnAReply) {
  limit_.Sent();
  EXPECT_FALSE(limit_.counting());
  limit_.Replied(1);
  EXPECT_FALSE(limit_.counting());

  limit_.Started();
  EXPECT_FALSE(limit_.counting());
  limit_.Sent();
  EXPECT_TRUE(limit_.counting());
  limit_.Replied(0);
  EXPECT_FALSE(limit_.counting());
  clock_.FastForwardBy(AgentReplyLimit::kLimit * 2);
  EXPECT_TRUE(ended_.empty());

  limit_.Sent();
  EXPECT_TRUE(limit_.counting());
  limit_.Ended();
  EXPECT_FALSE(limit_.counting());
  limit_.Sent();
  EXPECT_FALSE(limit_.counting());
  clock_.FastForwardBy(AgentReplyLimit::kLimit * 2);
  EXPECT_TRUE(ended_.empty());
}

TEST_F(AgentReplyLimitTest, ADialogWithNoJobEndsNothing) {
  limit_.DialogShown("an alert");
  limit_.Started();
  limit_.Ended();
  limit_.DialogShown("an alert");
  EXPECT_TRUE(ended_.empty());
}

}
}
