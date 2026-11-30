#include "browser_core/held_files_rule.h"

#include "testing/gtest/include/gtest/gtest.h"

namespace browser_core {
namespace {

TEST(HeldFilesRuleTest, FilesChosenInAHeldTabAreTold) {
  EXPECT_TRUE(TellsHeldFilesChosen(true, true));
}

TEST(HeldFilesRuleTest, ACancelInAHeldTabIsNotTold) {
  EXPECT_FALSE(TellsHeldFilesChosen(true, false));
}

TEST(HeldFilesRuleTest, FilesChosenInATabNobodyHoldsAreNotTold) {
  EXPECT_FALSE(TellsHeldFilesChosen(false, true));
  EXPECT_FALSE(TellsHeldFilesChosen(false, false));
}

}
}
