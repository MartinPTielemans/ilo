#include "browser_core/secure_connections_rule.h"

#include "base/feature_list.h"
#include "browser_core/public/browser_core.h"
#include "chrome/common/chrome_features.h"
#include "components/security_interstitials/core/features.h"
#include "testing/gtest/include/gtest/gtest.h"

namespace browser_core::secure_connections_rule {
namespace {

TEST(SecureConnectionsRuleTest, TheRowIsOnWhereverTheProfileWarns) {
  EXPECT_FALSE(IsOn(Mode::kOff));
  EXPECT_TRUE(IsOn(Mode::kBalanced));
  EXPECT_TRUE(IsOn(Mode::kStrict));
}

TEST(SecureConnectionsRuleTest, OnFromOffIsTheBalancedMode) {
  EXPECT_EQ(After(Mode::kOff, true), Mode::kBalanced);
}

TEST(SecureConnectionsRuleTest, OnWhileItWarnsAlreadyChangesNothing) {
  EXPECT_EQ(After(Mode::kBalanced, true), Mode::kBalanced);
  EXPECT_EQ(After(Mode::kStrict, true), Mode::kStrict);
}

TEST(SecureConnectionsRuleTest, OffIsOffFromEither) {
  EXPECT_EQ(After(Mode::kOff, false), Mode::kOff);
  EXPECT_EQ(After(Mode::kBalanced, false), Mode::kOff);
  EXPECT_EQ(After(Mode::kStrict, false), Mode::kOff);
}

TEST(SecureConnectionsRuleTest, ATabOfTheUsersHasTheWarning) {
  EXPECT_FALSE(NoWarning({.agents = false, .held = false}));
  EXPECT_FALSE(NoWarning({.agents = false, .held = true}));
}

TEST(SecureConnectionsRuleTest, AnAgentsTabNeverHasTheWarning) {
  EXPECT_TRUE(NoWarning({.agents = true, .held = false}));
}

TEST(SecureConnectionsRuleTest, ATabTheUserHoldsHasTheWarning) {
  EXPECT_FALSE(NoWarning({.agents = true, .held = true}));
}

TEST(SecureConnectionsRuleTest, ATabWithAPageBehindGoesBackToIt) {
  EXPECT_EQ(PutBackTo(true), PutBack::kBack);
}

TEST(SecureConnectionsRuleTest, ATabWithNoPageBehindCloses) {
  EXPECT_EQ(PutBackTo(false), PutBack::kClosed);
}

TEST(SecureConnectionsRuleTest, TheEntryIsKnownByItsTwoCodes) {
  EXPECT_STREQ(kEntryAction, "open_page");
  EXPECT_STREQ(kEntryReason, "not_secure");
}

TEST(SecureConnectionsRuleTest, TheHandBacksEntryHasAnActionOfItsOwn) {
  EXPECT_STREQ(kHandedBackAction, "handed_back_page");
  EXPECT_STRNE(kHandedBackAction, kEntryAction);
}

TEST(SecureConnectionsRuleTest, AnOpenHasTheLoadItsTabsInsertStarted) {
  Started kept;
  Ask(kept);
  Keep(kept, 6, 41);
  Keep(kept, 6, 0);
  EXPECT_EQ(TakeFor(kept, 6), 41);
  EXPECT_EQ(TakeFor(kept, 6), 0);
}

TEST(SecureConnectionsRuleTest, AStartOutsideAnOpenKeepsNoLoad) {
  Started kept;
  Keep(kept, 6, 41);
  EXPECT_EQ(TakeFor(kept, 6), 0);
  Ask(kept);
  Keep(kept, 6, 41);
  EXPECT_EQ(TakeFor(kept, 6), 41);
  Keep(kept, 8, 43);
  Ask(kept);
  EXPECT_EQ(TakeFor(kept, 8), 0);
}

TEST(SecureConnectionsRuleTest, ALoadIsItsOwnOpensOnly) {
  Started kept;
  Ask(kept);
  Keep(kept, 6, 41);
  Ask(kept);
  EXPECT_EQ(TakeFor(kept, 6), 0);
  EXPECT_EQ(TakeFor(kept, 7), 0);
}

TEST(SecureConnectionsRuleTest, AnOpenHasNoOtherTabsLoad) {
  Started kept;
  Ask(kept);
  Keep(kept, 6, 41);
  EXPECT_EQ(TakeFor(kept, 7), 0);
  EXPECT_EQ(TakeFor(kept, 6), 0);
}

TEST(SecureConnectionsRuleTest, AnOpenWithItsTabsLoadIsToldItsPageNeverOpenedOrWentOn) {
  Started started;
  Ask(started);
  Keep(started, 6, 41);
  Keep(started, 6, 0);
  Asked kept = {.load = TakeFor(started, 6), .opened = true};
  const Asked job = TakenBy(kept, true);
  ASSERT_TRUE(AskedFor(job, 41));
  EXPECT_STREQ(NotOpened(job.opened), "The tab couldn't open.");
  EXPECT_FALSE(AskedFor(job, 42));
  EXPECT_EQ(ToldAtClose(true, true,
                        {.went = false, .waits = true, .asked = job}),
            AtClose::kWentOn);
}

TEST(SecureConnectionsRuleTest, AnOpenWithNoLoadIsToldOnlyItsTabsEnd) {
  Started started;
  Ask(started);
  Keep(started, 6, 0);
  Asked kept = {.load = TakeFor(started, 6), .opened = true};
  const Asked job = TakenBy(kept, true);
  EXPECT_FALSE(AskedFor(job, 41));
  EXPECT_EQ(ToldAtClose(true, true,
                        {.went = false, .waits = true, .asked = job}),
            AtClose::kTabEnded);
}

TEST(SecureConnectionsRuleTest, TheWaitAfterAnOpenOrANavigateHasItsLoad) {
  Asked kept = {.load = 7, .opened = true};
  const Asked job = TakenBy(kept, true);
  EXPECT_EQ(job.load, 7);
  EXPECT_TRUE(job.opened);
}

TEST(SecureConnectionsRuleTest, ALoadIsOneJobsOnly) {
  Asked kept = {.load = 7};
  TakenBy(kept, true);
  EXPECT_EQ(kept.load, 0);
  EXPECT_EQ(TakenBy(kept, true).load, 0);
}

TEST(SecureConnectionsRuleTest, AJobThatIsntTheWaitDropsTheLoad) {
  Asked kept = {.load = 7};
  EXPECT_EQ(TakenBy(kept, false).load, 0);
  EXPECT_EQ(kept.load, 0);
  EXPECT_EQ(TakenBy(kept, true).load, 0);
}

TEST(SecureConnectionsRuleTest, TheJobThatAskedForTheStoppedLoadIsToldSo) {
  EXPECT_TRUE(AskedFor({.load = 7}, 7));
}

TEST(SecureConnectionsRuleTest, AJobThatAskedForNoLoadIsNeverToldSo) {
  EXPECT_FALSE(AskedFor({}, 7));
}

TEST(SecureConnectionsRuleTest, AJobThatAskedForAnotherLoadIsNeverToldSo) {
  EXPECT_FALSE(AskedFor({.load = 7}, 8));
}

TEST(SecureConnectionsRuleTest, APageNoNavigationOfAJobsOpenedEndsNoJob) {
  EXPECT_FALSE(AskedFor({}, 0));
  EXPECT_FALSE(AskedFor({.load = 7}, 0));
}

TEST(SecureConnectionsRuleTest, TheJobIsToldInTheAppsOwnTwoSentences) {
  EXPECT_STREQ(NotOpened(true), "The tab couldn't open.");
  EXPECT_STREQ(NotOpened(false), "The tab couldn't go there.");
}

TEST(SecureConnectionsRuleTest, AStepThatWentIsToldSoAsItsTabIsClosedAsNotSecure) {
  EXPECT_EQ(ToldAtClose(true, true, {.went = true}),
            AtClose::kWent);
}

TEST(SecureConnectionsRuleTest, AStepNotYetSentIsToldTheTabsEnd) {
  EXPECT_EQ(ToldAtClose(true, true, {.went = false}),
            AtClose::kTabEnded);
}

TEST(SecureConnectionsRuleTest, AStepThatWentIsToldSoBeforeAnyWaitsAnswer) {
  const Running step = {.went = true, .waits = false, .asked = {.load = 7, .opened = true}};
  EXPECT_EQ(ToldAtClose(true, true, step), AtClose::kWent);
}

TEST(SecureConnectionsRuleTest, AnOpensWaitIsToldItsPageWentOn) {
  const Running wait = {.waits = true, .asked = {.load = 7, .opened = true}};
  EXPECT_EQ(ToldAtClose(true, true, wait), AtClose::kWentOn);
}

TEST(SecureConnectionsRuleTest, AWaitThatIsntAnOpensIsToldTheTabsEnd) {
  const Running navigates = {.waits = true, .asked = {.load = 7, .opened = false}};
  EXPECT_EQ(ToldAtClose(true, true, navigates),
            AtClose::kTabEnded);
  const Running later = {.waits = true};
  EXPECT_EQ(ToldAtClose(true, true, later),
            AtClose::kTabEnded);
}

TEST(SecureConnectionsRuleTest, EveryOtherJobRunningIsToldTheTabsEnd) {
  EXPECT_EQ(ToldAtClose(true, true, {}), AtClose::kTabEnded);
}

TEST(SecureConnectionsRuleTest, AJobStillQueuedIsToldTheTabsEnd) {
  const Running wait = {.waits = true, .asked = {.load = 7, .opened = true}};
  EXPECT_EQ(ToldAtClose(true, false, wait),
            AtClose::kTabEnded);
  EXPECT_EQ(ToldAtClose(true, false, {.went = true}),
            AtClose::kTabEnded);
}

TEST(SecureConnectionsRuleTest, ATabThatClosesAnyOtherWayTellsEveryJobTheTabsEnd) {
  const Running wait = {.waits = true, .asked = {.load = 7, .opened = true}};
  EXPECT_EQ(ToldAtClose(false, true, {.went = true}),
            AtClose::kTabEnded);
  EXPECT_EQ(ToldAtClose(false, true, wait),
            AtClose::kTabEnded);
}

TEST(SecureConnectionsRuleTest, TheClicksAnswerIsTheHeadersObject) {
  EXPECT_STREQ(kClosedAnswer, R"({"closed":"not_secure"})");
}

TEST(SecureConnectionsRuleTest, AnEntryBuiltWithoutASiteNamesNone) {
  const bc_agent_activity entry = {
      .agent = "claude-code",
      .tab = 1,
      .action = "act",
      .refused = "",
      .failure = BC_AGENT_FAILURE_NONE,
  };
  EXPECT_EQ(entry.site, nullptr);
}

TEST(SecureConnectionsRuleTest, AProfileThatNeverChoseWarnsByTheEnginesDefaults) {
  EXPECT_EQ(features::kHttpsUpgrades.default_state, base::FEATURE_ENABLED_BY_DEFAULT);
  EXPECT_EQ(features::kHttpsFirstBalancedMode.default_state, base::FEATURE_ENABLED_BY_DEFAULT);
  EXPECT_EQ(features::kHttpsFirstBalancedModeAutoEnable.default_state,
            base::FEATURE_ENABLED_BY_DEFAULT);
  EXPECT_EQ(features::kHttpsFirstModeIncognito.default_state, base::FEATURE_ENABLED_BY_DEFAULT);
  EXPECT_EQ(security_interstitials::features::kHttpsFirstDialogUi.default_state,
            base::FEATURE_ENABLED_BY_DEFAULT);
}

}
}
