#include "browser_core/page_in_field_rule.h"

#include "testing/gtest/include/gtest/gtest.h"

namespace browser_core {
namespace {

using Now = PageInField::Now;

constexpr Now kTyping = {.agents = true, .editable = true, .focused = true, .key = true};

TEST(PageInFieldRuleTest, OnlyAnAgentsTabSaysItAndOnlyAsItChanges) {
  PageInField users;
  EXPECT_EQ(users.Update({.editable = true, .focused = true, .key = true}), std::nullopt);

  PageInField field;
  EXPECT_EQ(field.Update(kTyping), true);
  EXPECT_EQ(field.Update(kTyping), std::nullopt);
  EXPECT_EQ(field.Update({.agents = true, .focused = true, .key = true}), false);
  EXPECT_EQ(field.Update({.agents = true, .focused = true, .key = true}), std::nullopt);
}

TEST(PageInFieldRuleTest, TheWindowOrTheUIGoingLetsTheFieldGo) {
  PageInField field;
  EXPECT_EQ(field.Update(kTyping), true);
  EXPECT_EQ(field.Update({.agents = true, .editable = true, .focused = true}), false);
  EXPECT_EQ(field.Update(kTyping), true);
  EXPECT_EQ(field.Update({.agents = true, .editable = true, .key = true}), false);
  EXPECT_EQ(field.Update(kTyping), true);
  EXPECT_EQ(field.Update({.editable = true, .focused = true, .key = true}), false);
}

TEST(PageInFieldRuleTest, ClosingSaysFalseOnlyAfterTrue) {
  PageInField field;
  EXPECT_EQ(field.Closed(), std::nullopt);
  EXPECT_EQ(field.Update(kTyping), true);
  EXPECT_EQ(field.Closed(), false);
  EXPECT_EQ(field.Closed(), std::nullopt);
}

}
}
