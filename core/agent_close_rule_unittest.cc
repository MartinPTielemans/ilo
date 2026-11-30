#include "browser_core/agent_close_rule.h"

#include "testing/gtest/include/gtest/gtest.h"

namespace browser_core {
namespace {

using Answer = AgentCloseAsk::Answer;
using Does = AgentArchive::Does;

TEST(AgentArchiveRuleTest, APageThatMayAskStaysHandedUnlessDiscarded) {
  EXPECT_EQ((AgentArchive{.handed = true, .asks = true}).What(), Does::kAsks);
  EXPECT_EQ((AgentArchive{.handed = true, .asks = true, .discard = true}).What(), Does::kArchives);
  EXPECT_EQ((AgentArchive{.handed = true}).What(), Does::kArchives);
}

TEST(AgentArchiveRuleTest, OnlyAHandedTabTheUserDoesntHold) {
  EXPECT_EQ((AgentArchive{.discard = true}).What(), Does::kRefused);
  EXPECT_EQ((AgentArchive{.handed = true, .held = true, .discard = true}).What(), Does::kRefused);
  EXPECT_EQ((AgentArchive{.handed = true, .pinned = true, .discard = true}).What(), Does::kPinned);
}

TEST(AgentArchiveRuleTest, ATabThatWentBackButStaysIsReturnedNotRefused) {
  using Came = AgentArchive::Came;
  EXPECT_EQ(AgentArchive::After(true, false), Came::kReturned);
  EXPECT_EQ(AgentArchive::After(true, true), Came::kArchived);
  EXPECT_EQ(AgentArchive::After(false, false), Came::kStaysHanded);
}

TEST(AgentCloseRuleTest, APageThatDoesntAskIsAnsweredAsItsTabGoes) {
  AgentCloseAsk ask;
  AgentCloseAsk::Step agreed = ask.PageAnswered(true);
  EXPECT_FALSE(agreed.close);
  EXPECT_FALSE(agreed.answer);
  EXPECT_EQ(ask.PageGone(false).answer, Answer::kClosed);
}

TEST(AgentCloseRuleTest, APageThatAsksStaysOpen) {
  AgentCloseAsk ask;
  AgentCloseAsk::Step asked = ask.PageAnswered(false);
  EXPECT_FALSE(asked.close);
  EXPECT_EQ(asked.answer, Answer::kAsks);
}

TEST(AgentCloseRuleTest, AnsweredOnceWhateverComesAfter) {
  AgentCloseAsk ask;
  ASSERT_EQ(ask.PageAnswered(false).answer, Answer::kAsks);
  EXPECT_FALSE(ask.PageAnswered(true).answer);
  EXPECT_FALSE(ask.Navigated().answer);
  EXPECT_FALSE(ask.RendererGone().close);
  EXPECT_FALSE(ask.TimedOut().close);
  EXPECT_FALSE(ask.PageGone(false).answer);
}

TEST(AgentCloseRuleTest, ATabClosedMeanwhileIsClosed) {
  AgentCloseAsk ask;
  EXPECT_EQ(ask.PageGone(false).answer, Answer::kClosed);
}

TEST(AgentCloseRuleTest, AnUnloadedTabStays) {
  AgentCloseAsk ask;
  EXPECT_EQ(ask.PageGone(true).answer, Answer::kStays);
}

TEST(AgentCloseRuleTest, ATabThatWentToAnotherPageStays) {
  AgentCloseAsk ask;
  EXPECT_EQ(ask.Navigated().answer, Answer::kStays);
}

TEST(AgentCloseRuleTest, AnAgreedCloseGoesOnPastANavigation) {
  AgentCloseAsk ask;
  ask.PageAnswered(true);
  EXPECT_FALSE(ask.Navigated().answer);
  EXPECT_EQ(ask.PageGone(false).answer, Answer::kClosed);
}

TEST(AgentCloseRuleTest, ACrashOrTheDeadlineClosesTheTab) {
  for (bool crashed : {true, false}) {
    AgentCloseAsk ask;
    AgentCloseAsk::Step step = crashed ? ask.RendererGone() : ask.TimedOut();
    EXPECT_TRUE(step.close);
    EXPECT_FALSE(step.answer);
    AgentCloseAsk::Step closing = ask.Closing(false);
    EXPECT_TRUE(closing.close);
    EXPECT_FALSE(closing.answer);
    EXPECT_EQ(ask.PageGone(false).answer, Answer::kClosed);
  }
}

TEST(AgentCloseRuleTest, ACrashOrTheDeadlineLeavesATabThatBecameTheUsers) {
  for (bool crashed : {true, false}) {
    AgentCloseAsk ask;
    ASSERT_TRUE((crashed ? ask.RendererGone() : ask.TimedOut()).close);
    AgentCloseAsk::Step closing = ask.Closing(true);
    EXPECT_FALSE(closing.close);
    EXPECT_EQ(closing.answer, Answer::kStays);
    EXPECT_FALSE(ask.PageGone(false).answer);
  }
}

TEST(AgentCloseRuleTest, AnAgreedCloseThatHangsClosesAtTheDeadline) {
  AgentCloseAsk ask;
  ask.PageAnswered(true);
  EXPECT_TRUE(ask.TimedOut().close);
  EXPECT_TRUE(ask.Closing(false).close);
}

TEST(AgentCloseRuleTest, AnAgreedCloseGoesOnThoughTheTabBecameTheUsers) {
  AgentCloseAsk ask;
  ask.PageAnswered(true);
  ASSERT_TRUE(ask.TimedOut().close);
  EXPECT_TRUE(ask.Closing(true).close);
  EXPECT_EQ(ask.PageGone(false).answer, Answer::kClosed);
}

TEST(AgentCloseRuleTest, ACloseThatDidntHappenIsAnsweredStays) {
  AgentCloseAsk ask;
  ASSERT_TRUE(ask.TimedOut().close);
  ASSERT_TRUE(ask.Closing(false).close);
  EXPECT_EQ(ask.StillThere().answer, Answer::kStays);
  EXPECT_FALSE(ask.PageGone(false).answer);
}

TEST(AgentCloseRuleTest, AnAnswerBeforeTheCoresCloseStands) {
  AgentCloseAsk ask;
  ASSERT_TRUE(ask.TimedOut().close);
  ASSERT_EQ(ask.PageAnswered(false).answer, Answer::kAsks);
  AgentCloseAsk::Step closing = ask.Closing(false);
  EXPECT_FALSE(closing.close);
  EXPECT_FALSE(closing.answer);
}

}
}
