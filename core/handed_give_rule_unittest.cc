#include "browser_core/handed_give_rule.h"

#include "testing/gtest/include/gtest/gtest.h"

namespace browser_core::handed_give_rule {
namespace {

Tab Fit() {
  return {.users = true, .to_agent = true, .same_profile = true, .web_page = true};
}

TEST(HandedGiveRuleTest, ATabAtAWebPageIsGiven) {
  EXPECT_TRUE(MayGive(Fit()));
}

TEST(HandedGiveRuleTest, OnlyATabOfTheUsersListedSpaces) {
  Tab tab = Fit();
  tab.users = false;
  EXPECT_FALSE(MayGive(tab));
}

TEST(HandedGiveRuleTest, OnlyIntoAnAgentsSpaceOfTheSameProfile) {
  Tab tab = Fit();
  tab.to_agent = false;
  EXPECT_FALSE(MayGive(tab));
  tab = Fit();
  tab.same_profile = false;
  EXPECT_FALSE(MayGive(tab));
}

TEST(HandedGiveRuleTest, ATabInALiveFolderIsRefused) {
  Tab tab = Fit();
  tab.live_folder = true;
  EXPECT_FALSE(MayGive(tab));
}

TEST(HandedGiveRuleTest, AFavoriteInASplitViewOfFavoritesIsRefused) {
  Tab tab = Fit();
  tab.favorite_split = true;
  EXPECT_FALSE(MayGive(tab));
}

TEST(HandedGiveRuleTest, ATabKeepingAHandedFavoritesTileIsRefused) {
  Tab tab = Fit();
  tab.stands_in = true;
  EXPECT_FALSE(MayGive(tab));
}

TEST(HandedGiveRuleTest, APageThatIsntHttpOrHttpsIsRefused) {
  Tab tab = Fit();
  tab.web_page = false;
  EXPECT_FALSE(MayGive(tab));
}

TEST(HandedGiveRuleTest, AWebPageInTheSystemsEngineIsGiven) {
  Tab tab = Fit();
  tab.web_page = false;
  tab.system_page = true;
  EXPECT_TRUE(MayGive(tab));
  tab.dialog = true;
  EXPECT_FALSE(MayGive(tab));
}

TEST(HandedGiveRuleTest, ATabUsingTheCameraIsGiven) {
  Tab tab = Fit();
  tab.camera = true;
  EXPECT_TRUE(MayGive(tab));
}

TEST(HandedGiveRuleTest, ATabUsingTheMicrophoneIsGiven) {
  Tab tab = Fit();
  tab.microphone = true;
  EXPECT_TRUE(MayGive(tab));
}

TEST(HandedGiveRuleTest, ATabUsingBothIsGiven) {
  Tab tab = Fit();
  tab.camera = true;
  tab.microphone = true;
  EXPECT_TRUE(MayGive(tab));
}

TEST(HandedGiveRuleTest, ATabInACallThatSharesTheScreenIsRefused) {
  Tab tab = Fit();
  tab.camera = true;
  tab.microphone = true;
  tab.screen = true;
  EXPECT_FALSE(MayGive(tab));
}

TEST(HandedGiveRuleTest, ATabSharingTheScreenIsRefused) {
  Tab tab = Fit();
  tab.screen = true;
  EXPECT_FALSE(MayGive(tab));
}

TEST(HandedGiveRuleTest, ATabWhosePageAsksForAPermissionIsRefused) {
  Tab tab = Fit();
  tab.permission_asked = true;
  EXPECT_FALSE(MayGive(tab));
}

TEST(HandedGiveRuleTest, ATabWithAPagesDialogUpIsRefused) {
  Tab tab = Fit();
  tab.dialog = true;
  EXPECT_FALSE(MayGive(tab));
}

TEST(HandedGiveRuleTest, ATabWhoseSignInFormHasASavedLoginIsRefused) {
  Tab tab = Fit();
  tab.saved_login = true;
  EXPECT_FALSE(MayGive(tab));
}

TEST(HandedGiveRuleTest, ATabUsingADeviceIsRefused) {
  Tab tab = Fit();
  tab.device = true;
  EXPECT_FALSE(MayGive(tab));
}

TEST(HandedGiveRuleTest, ATabHoldingTheUsersFilesIsRefused) {
  Tab tab = Fit();
  tab.files = true;
  EXPECT_FALSE(MayGive(tab));
}

}
}
