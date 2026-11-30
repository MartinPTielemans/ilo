#include "browser_core/agent_splash_rule.h"

#include <string>
#include <utility>
#include <vector>

#include "testing/gtest/include/gtest/gtest.h"

namespace browser_core {
namespace {

base::DictValue Flag(const std::string& name) {
  return base::DictValue().Set("name", name).Set(
      "value", base::DictValue().Set("type", "booleanOrUndefined").Set("value", true));
}

base::DictValue Node(const std::string& role, std::vector<std::string> flags = {}) {
  base::ListValue properties;
  for (const std::string& flag : flags) {
    properties.Append(Flag(flag));
  }
  return base::DictValue()
      .Set("role", base::DictValue().Set("type", "role").Set("value", role))
      .Set("properties", std::move(properties));
}

template <typename... Nodes>
base::ListValue Tree(Nodes... nodes) {
  base::ListValue tree;
  tree.Append(Node("RootWebArea", {"focusable"}));
  (tree.Append(std::move(nodes)), ...);
  return tree;
}

std::vector<base::ListValue> Trees(base::ListValue main, base::ListValue frame) {
  std::vector<base::ListValue> trees;
  trees.push_back(std::move(main));
  trees.push_back(std::move(frame));
  return trees;
}

std::vector<base::ListValue> Page(base::ListValue main) {
  std::vector<base::ListValue> trees;
  trees.push_back(std::move(main));
  return trees;
}

TEST(AgentSplashRuleTest, AProgressBarWithNothingToActOnIsASplash) {
  EXPECT_TRUE(IsSplash(Page(Tree(Node("StaticText"), Node("progressbar")))));
}

TEST(AgentSplashRuleTest, ANodeMarkedBusyIsASplash) {
  EXPECT_TRUE(IsSplash(Page(Tree(Node("generic", {"busy"}), Node("StaticText")))));
}

TEST(AgentSplashRuleTest, AProgressBarInAFrameIsASplash) {
  EXPECT_TRUE(IsSplash(Trees(Tree(Node("StaticText"), Node("Iframe", {"focusable"})),
                             Tree(Node("progressbar")))));
}

TEST(AgentSplashRuleTest, SomethingToActOnMeansTheContentIsThere) {
  EXPECT_FALSE(IsSplash(Page(Tree(Node("progressbar"), Node("button", {"focusable"})))));
}

TEST(AgentSplashRuleTest, ALinkInAFrameMeansTheContentIsThere) {
  EXPECT_FALSE(IsSplash(Trees(Tree(Node("Iframe", {"focusable"})),
                              Tree(Node("progressbar"), Node("link", {"focusable"})))));
}

TEST(AgentSplashRuleTest, AProgressBarWithAValueIsntASplash) {
  base::DictValue bar = Node("progressbar");
  bar.Set("value", base::DictValue().Set("type", "number").Set("value", 40));
  EXPECT_FALSE(IsSplash(Page(Tree(std::move(bar)))));
}

TEST(AgentSplashRuleTest, APageWithNothingLoadingIsntASplash) {
  EXPECT_FALSE(IsSplash(Page(Tree(Node("heading"), Node("StaticText")))));
}

TEST(AgentSplashRuleTest, AnIgnoredProgressBarDoesntCount) {
  base::DictValue bar = Node("progressbar");
  bar.Set("ignored", true);
  EXPECT_FALSE(IsSplash(Page(Tree(std::move(bar), Node("StaticText")))));
}

TEST(AgentSplashRuleTest, AnUnreadFrameIsNoSplash) {
  EXPECT_FALSE(IsSplash(Trees(Tree(Node("Iframe", {"focusable"})), base::ListValue())));
}

}
}
