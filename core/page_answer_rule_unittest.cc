#include "browser_core/page_answer_rule.h"

#include "testing/gtest/include/gtest/gtest.h"

namespace browser_core::page_answer_rule {
namespace {

Key Press(int at_ms, int code = 0x26) {
  return {.time = base::TimeTicks() + base::Milliseconds(at_ms), .code = code};
}

TEST(PageAnswerRule, APageAnsweringInTimeIsFollowedAndNeverGivenUpOn) {
  Wait wait;
  wait.Ask(Press(1));
  wait.Answered(Press(1));
  EXPECT_FALSE(wait.GiveUp());
  EXPECT_FALSE(wait.Late(Press(1)));
}

TEST(PageAnswerRule, ASilentPageIsGivenUpOnOnce) {
  Wait wait;
  wait.Ask(Press(1));
  EXPECT_TRUE(wait.GiveUp());
  EXPECT_FALSE(wait.GiveUp());
}

TEST(PageAnswerRule, TheAnswerAfterGivingUpIsDroppedOnce) {
  Wait wait;
  wait.Ask(Press(1));
  ASSERT_TRUE(wait.GiveUp());
  wait.Answered(Press(1));
  EXPECT_TRUE(wait.Late(Press(1)));
  EXPECT_FALSE(wait.Late(Press(1)));
}

TEST(PageAnswerRule, AnAnswerForAnotherKeyIsntDroppedNorStopsTheWait) {
  Wait wait;
  wait.Ask(Press(1));
  ASSERT_TRUE(wait.GiveUp());
  EXPECT_FALSE(wait.Late(Press(2)));
  EXPECT_FALSE(wait.Late(Press(1, 0x21)));
  wait.Ask(Press(3));
  wait.Answered(Press(2));
  EXPECT_TRUE(wait.GiveUp());
}

TEST(PageAnswerRule, EveryPressGivenUpOnDropsItsOwnLateAnswer) {
  Wait wait;
  for (int at : {1, 2, 3}) {
    wait.Ask(Press(at));
    ASSERT_TRUE(wait.GiveUp());
  }
  for (int at : {1, 2, 3}) {
    EXPECT_TRUE(wait.Late(Press(at)));
  }
}

TEST(PageAnswerRule, AForgottenWaitIsntGivenUpOn) {
  Wait wait;
  wait.Ask(Press(1));
  wait.Forget();
  EXPECT_FALSE(wait.GiveUp());
  EXPECT_FALSE(wait.Late(Press(1)));
}

}
}
