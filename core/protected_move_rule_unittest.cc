#include "browser_core/protected_move_rule.h"

#include "testing/gtest/include/gtest/gtest.h"

namespace browser_core {
namespace {

using Answer = ProtectedAnswer;

ProtectedAsk Ask() {
  ProtectedAsk ask;
  ask.now = base::TimeTicks() + base::Hours(1);
  ask.allowed = true;
  ask.own_site = true;
  return ask;
}

TEST(ProtectedMoveRuleTest, TheUsersPressMovesTheTab) {
  ProtectedAsk ask = Ask();
  ask.users_input = ask.now - base::Seconds(1);
  EXPECT_EQ(AnswerProtectedAsk(ask), Answer::kMove);
}

TEST(ProtectedMoveRuleTest, AnAskWithNoPressGetsTheNote) {
  EXPECT_EQ(AnswerProtectedAsk(Ask()), Answer::kNote);
}

TEST(ProtectedMoveRuleTest, AnAskLongAfterThePressGetsTheNote) {
  ProtectedAsk ask = Ask();
  ask.users_input = ask.now - kPressLifespan - base::Milliseconds(1);
  EXPECT_EQ(AnswerProtectedAsk(ask), Answer::kNote);
}

TEST(ProtectedMoveRuleTest, AnAgentsPressThenALateAskGetsTheNote) {
  ProtectedAsk ask = Ask();
  ask.agents_input = ask.now - base::Seconds(2);
  EXPECT_EQ(AnswerProtectedAsk(ask), Answer::kNote);
}

TEST(ProtectedMoveRuleTest, AnAgentsPressAfterTheUsersGetsTheNote) {
  ProtectedAsk ask = Ask();
  ask.users_input = ask.now - base::Seconds(3);
  ask.agents_input = ask.now - base::Seconds(1);
  EXPECT_EQ(AnswerProtectedAsk(ask), Answer::kNote);
}

TEST(ProtectedMoveRuleTest, TheUsersPressAfterAnAgentsMoves) {
  ProtectedAsk ask = Ask();
  ask.agents_input = ask.now - base::Seconds(3);
  ask.users_input = ask.now - base::Seconds(1);
  EXPECT_EQ(AnswerProtectedAsk(ask), Answer::kMove);
}

TEST(ProtectedMoveRuleTest, APageThatWouldLoseSomethingAsksFirst) {
  for (int each = 0; each < 3; ++each) {
    ProtectedAsk ask = Ask();
    ask.users_input = ask.now - base::Seconds(1);
    ask.typed = each == 0;
    ask.asks_before_leaving = each == 1;
    ask.capturing = each == 2;
    EXPECT_EQ(AnswerProtectedAsk(ask), each == 2 ? Answer::kAskCapturing : Answer::kAskTyped);
  }
}

TEST(ProtectedMoveRuleTest, WithoutAPressAPageWithTypingGetsTheNote) {
  ProtectedAsk ask = Ask();
  ask.typed = true;
  EXPECT_EQ(AnswerProtectedAsk(ask), Answer::kNote);
}

TEST(ProtectedMoveRuleTest, NoMoveWhereTheTabOrSiteStays) {
  for (int each = 0; each < 4; ++each) {
    ProtectedAsk ask = Ask();
    ask.users_input = ask.now - base::Seconds(1);
    ask.allowed = each != 0;
    ask.preview = each == 1;
    ask.kept_in_chromium = each == 2;
    ask.own_site = each != 3;
    EXPECT_EQ(AnswerProtectedAsk(ask), Answer::kNote) << each;
  }
}

constexpr int64_t kPageBefore = 7;
constexpr int64_t kPageAfter = 8;

TEST(ProtectedMoveRuleTest, APressOnThePageBeforeGetsTheNote) {
  ProtectedAsk ask = Ask();
  DocumentPresses presses;
  presses.Users(kPageBefore, ask.now - base::Seconds(1), std::nullopt);
  presses.Fill(kPageAfter, ask);
  EXPECT_EQ(AnswerProtectedAsk(ask), Answer::kNote);
  presses.Fill(kPageBefore, ask);
  EXPECT_EQ(AnswerProtectedAsk(ask), Answer::kMove);
}

TEST(ProtectedMoveRuleTest, AnAgentsInputOnThePageBeforeDoesntCount) {
  ProtectedAsk ask = Ask();
  DocumentPresses presses;
  presses.Users(kPageAfter, ask.now - base::Seconds(2), std::nullopt);
  presses.Agents(kPageBefore, ask.now - base::Seconds(1));
  presses.Fill(kPageAfter, ask);
  EXPECT_EQ(AnswerProtectedAsk(ask), Answer::kMove);
}

TEST(ProtectedMoveRuleTest, AKeyTheBrowserRanGivesThePageNoPress) {
  const base::TimeTicks key = base::TimeTicks() + base::Minutes(59);
  ProtectedAsk ask = Ask();
  DocumentPresses presses;
  presses.Users(kPageAfter, ask.now - base::Seconds(1), key);
  presses.TakenBack(key);
  presses.Fill(kPageAfter, ask);
  EXPECT_EQ(AnswerProtectedAsk(ask), Answer::kNote);
  presses.Users(kPageAfter, ask.now - base::Seconds(2), std::nullopt);
  presses.Users(kPageAfter, ask.now - base::Seconds(1), key);
  presses.TakenBack(key);
  presses.Fill(kPageAfter, ask);
  EXPECT_EQ(ask.users_input, ask.now - base::Seconds(2));
  EXPECT_EQ(AnswerProtectedAsk(ask), Answer::kMove);
  presses.Users(kPageAfter, ask.now - base::Seconds(1), key);
  presses.Fill(kPageAfter, ask);
  EXPECT_EQ(ask.users_input, ask.now - base::Seconds(1));
  presses.Users(kPageAfter, ask.now - base::Milliseconds(500), std::nullopt);
  presses.TakenBack(key);
  presses.Fill(kPageAfter, ask);
  EXPECT_EQ(ask.users_input, ask.now - base::Milliseconds(500));
}

TEST(ProtectedMoveRuleTest, KeysSentBeforeThePageLeftTheFirstAreAllTakenBack) {
  const base::TimeTicks first = base::TimeTicks() + base::Minutes(58);
  const base::TimeTicks second = base::TimeTicks() + base::Minutes(59);
  ProtectedAsk ask = Ask();
  DocumentPresses presses;
  presses.Users(kPageAfter, ask.now - base::Seconds(3), std::nullopt);
  presses.Users(kPageAfter, ask.now - base::Seconds(2), first);
  presses.Users(kPageAfter, ask.now - base::Seconds(1), second);
  presses.TakenBack(first);
  presses.TakenBack(second);
  presses.Fill(kPageAfter, ask);
  EXPECT_EQ(ask.users_input, ask.now - base::Seconds(3));
  presses = DocumentPresses();
  presses.Users(kPageAfter, ask.now - base::Seconds(2), first);
  presses.Users(kPageAfter, ask.now - base::Seconds(1), second);
  presses.TakenBack(second);
  presses.TakenBack(first);
  presses.Fill(kPageAfter, ask);
  EXPECT_EQ(AnswerProtectedAsk(ask), Answer::kNote);
}

TEST(ProtectedMoveRuleTest, TheUsersFreshPressIsTheLast) {
  const base::TimeTicks now = base::TimeTicks() + base::Hours(1);
  DocumentPresses presses;
  EXPECT_FALSE(presses.UsersLast(7, now));
  presses.Users(7, now - base::Seconds(1), std::nullopt);
  EXPECT_TRUE(presses.UsersLast(7, now));
  EXPECT_FALSE(presses.UsersLast(8, now));
  EXPECT_FALSE(presses.UsersLast(7, now + kPressLifespan));
}

TEST(ProtectedMoveRuleTest, AnAgentsPressAfterTheUsersIsTheLast) {
  const base::TimeTicks now = base::TimeTicks() + base::Hours(1);
  DocumentPresses presses;
  presses.Users(7, now - base::Seconds(2), std::nullopt);
  presses.Agents(7, now - base::Seconds(1));
  EXPECT_FALSE(presses.UsersLast(7, now));
  presses.Users(7, now, std::nullopt);
  EXPECT_TRUE(presses.UsersLast(7, now));
}
}
}
