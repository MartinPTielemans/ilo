#include "browser_core/cdp_values.h"

#include <optional>
#include <string>
#include <utility>

#include "base/containers/span.h"
#include "base/json/json_reader.h"
#include "base/values.h"
#include "testing/gtest/include/gtest/gtest.h"

namespace browser_core {
namespace {

base::DictValue Node(std::initializer_list<const char*> attributes) {
  base::ListValue list;
  for (const char* each : attributes) {
    list.Append(each);
  }
  return base::DictValue().Set("attributes", std::move(list));
}

base::ListValue Quad(std::initializer_list<double> points) {
  base::ListValue quad;
  for (double each : points) {
    quad.Append(each);
  }
  return quad;
}

TEST(CdpValuesTest, AnAttributeIsFoundByItsExactName) {
  const base::DictValue node = Node({"id", "main", "type", "email", "TYPE", "text"});
  EXPECT_EQ(CdpAttribute(node, "type"), "email");
  EXPECT_EQ(CdpAttribute(node, "TYPE"), "text");
  EXPECT_EQ(CdpAttribute(node, "id"), "main");
  EXPECT_EQ(CdpAttribute(node, "main"), std::nullopt);
  EXPECT_EQ(CdpAttribute(node, "missing"), std::nullopt);
}

TEST(CdpValuesTest, AnyCaseFindsTheFirstAttributeWhateverItsCase) {
  const base::DictValue node = Node({"Type", "email", "type", "text"});
  EXPECT_EQ(CdpAttributeAnyCase(node, "TYPE"), "email");
  EXPECT_EQ(CdpAttribute(node, "TYPE"), std::nullopt);
}

TEST(CdpValuesTest, BrokenAttributeListsFindNothing) {
  EXPECT_EQ(CdpAttribute(base::DictValue(), "id"), std::nullopt);
  EXPECT_EQ(CdpAttribute(Node({"id"}), "id"), std::nullopt);
  base::DictValue numbers =
      base::DictValue().Set("attributes", base::ListValue().Append("id").Append(4));
  EXPECT_EQ(CdpAttribute(numbers, "id"), std::nullopt);
}

base::DictValue Element(const char* name,
                        int id,
                        std::initializer_list<const char*> attributes,
                        base::ListValue children = base::ListValue()) {
  return Node(attributes)
      .Set("nodeType", 1)
      .Set("nodeName", name)
      .Set("backendNodeId", id)
      .Set("children", std::move(children));
}

base::DictValue ShadowRoot(const char* kind, base::ListValue children) {
  return base::DictValue()
      .Set("nodeType", 11)
      .Set("shadowRootType", kind)
      .Set("children", std::move(children));
}

std::optional<int> TypedInto(const base::DictValue& node) {
  return CdpTypingField(node).FindInt("backendNodeId");
}

TEST(CdpValuesTest, AFieldThatTakesTextIsTypedIntoItself) {
  EXPECT_EQ(TypedInto(Element("INPUT", 1, {"role", "combobox", "type", "text"})), 1);
  EXPECT_EQ(TypedInto(Element("INPUT", 2, {"role", "combobox"})), 2);
  EXPECT_EQ(TypedInto(Element("TEXTAREA", 3, {})), 3);
  EXPECT_EQ(TypedInto(Element("DIV", 4, {"role", "combobox", "contenteditable", "true"},
                              base::ListValue().Append(Element("INPUT", 5, {})))),
            4);
}

TEST(CdpValuesTest, AComboboxWrapperIsTypedIntoTheFieldInsideIt) {
  const base::DictValue wrapper = Element(
      "DIV", 1, {"role", "combobox", "aria-expanded", "false"},
      base::ListValue()
          .Append(Element("SPAN", 2, {}))
          .Append(Element("DIV", 3, {},
                          base::ListValue()
                              .Append(Element("INPUT", 4, {"type", "hidden"}))
                              .Append(Element("INPUT", 5, {"type", "search"}))))
          .Append(Element("INPUT", 6, {"type", "text"})));
  EXPECT_EQ(TypedInto(wrapper), 5);
}

TEST(CdpValuesTest, AnEditableElementInsideAWrapperTakesTheTyping) {
  const base::DictValue wrapper = Element(
      "DIV", 1, {"role", "combobox"},
      base::ListValue()
          .Append(Element("DIV", 2, {"contenteditable", "false"}))
          .Append(Element("DIV", 3, {"contenteditable", ""})));
  EXPECT_EQ(TypedInto(wrapper), 3);
}

TEST(CdpValuesTest, AWrappersOpenShadowTreeIsSearchedButNotAFieldsOwn) {
  const base::DictValue component =
      Element("SEARCH-BOX", 1, {"role", "combobox"})
          .Set("shadowRoots",
               base::ListValue().Append(ShadowRoot(
                   "open", base::ListValue().Append(Element("INPUT", 2, {"type", "text"})))));
  EXPECT_EQ(TypedInto(component), 2);

  base::ListValue inner =
      base::ListValue().Append(Element("DIV", 5, {"contenteditable", "true"}));
  const base::DictValue chooser =
      Element("SELECT", 3, {}, base::ListValue().Append(Element("OPTION", 4, {})))
          .Set("shadowRoots",
               base::ListValue().Append(ShadowRoot("user-agent", std::move(inner))));
  EXPECT_EQ(TypedInto(chooser), 3);
}

TEST(CdpValuesTest, APasswordFieldInsideAWrapperIsTheOneFound) {
  const base::DictValue wrapper =
      Element("DIV", 1, {"role", "combobox"},
              base::ListValue()
                  .Append(Element("INPUT", 2, {"type", "Password"}))
                  .Append(Element("INPUT", 3, {"type", "text"})));
  EXPECT_EQ(TypedInto(wrapper), 2);
}

TEST(CdpValuesTest, AnElementWithNoFieldInsideIsTypedIntoItself) {
  const base::DictValue buttons =
      Element("DIV", 1, {"role", "combobox", "tabindex", "0"},
              base::ListValue()
                  .Append(Element("INPUT", 2, {"type", "checkbox"}))
                  .Append(Element("BUTTON", 3, {})));
  EXPECT_EQ(TypedInto(buttons), 1);
}

TEST(CdpValuesTest, AQuadsBoundsHoldAllFourCorners) {
  EXPECT_EQ(CdpQuadBounds(Quad({10, 20, 110, 20, 110, 70, 10, 70})), gfx::RectF(10, 20, 100, 50));
  EXPECT_EQ(CdpQuadBounds(Quad({50, 0, 100, 50, 50, 100, 0, 50})), gfx::RectF(0, 0, 100, 100));
}

TEST(CdpValuesTest, AShortQuadHasNoBounds) {
  EXPECT_EQ(CdpQuadBounds(Quad({0, 0, 1, 1, 2, 2})), std::nullopt);
  EXPECT_EQ(CdpQuadBounds(base::ListValue()), std::nullopt);
}

TEST(CdpValuesTest, ACommandCarriesItsSessionOnlyWhenGiven) {
  std::optional<std::string> top =
      CdpCommand(3, "DOM.getDocument", base::DictValue().Set("depth", 0), "");
  ASSERT_TRUE(top);
  std::optional<base::DictValue> parsed = base::JSONReader::ReadDict(*top, base::JSON_PARSE_RFC);
  ASSERT_TRUE(parsed);
  EXPECT_EQ(parsed->FindInt("id"), 3);
  EXPECT_EQ(*parsed->FindString("method"), "DOM.getDocument");
  EXPECT_EQ(parsed->FindIntByDottedPath("params.depth"), 0);
  EXPECT_FALSE(parsed->Find("sessionId"));

  std::optional<std::string> framed = CdpCommand(4, "Network.enable", base::DictValue(), "s1");
  ASSERT_TRUE(framed);
  parsed = base::JSONReader::ReadDict(*framed, base::JSON_PARSE_RFC);
  ASSERT_TRUE(parsed);
  EXPECT_EQ(*parsed->FindString("sessionId"), "s1");
}

TEST(CdpValuesTest, OnlyAJsonObjectParses) {
  const std::string reply = R"({"id": 7, "result": {"ok": true}})";
  std::optional<base::DictValue> parsed = CdpParse(base::as_byte_span(reply));
  ASSERT_TRUE(parsed);
  EXPECT_EQ(parsed->FindInt("id"), 7);
  const std::string list = "[1, 2]";
  EXPECT_FALSE(CdpParse(base::as_byte_span(list)));
  const std::string broken = "{\"id\": ";
  EXPECT_FALSE(CdpParse(base::as_byte_span(broken)));
}

TEST(CdpValuesTest, AResponseIsItsResultOrItsError) {
  const base::DictValue answered =
      base::DictValue().Set("id", 1).Set("result", base::DictValue().Set("nodeId", 5));
  CdpOutcome outcome = CdpOutcomeOf(&answered);
  EXPECT_TRUE(outcome.ok);
  EXPECT_EQ(outcome.json, R"({"nodeId":5})");

  const base::DictValue empty = base::DictValue().Set("id", 2);
  outcome = CdpOutcomeOf(&empty);
  EXPECT_TRUE(outcome.ok);
  EXPECT_EQ(outcome.json, "{}");

  const base::DictValue failed = base::DictValue().Set("id", 3).Set(
      "error", base::DictValue().Set("code", -32601).Set("message", "Not found"));
  outcome = CdpOutcomeOf(&failed);
  EXPECT_FALSE(outcome.ok);
  EXPECT_EQ(outcome.json, R"({"code":-32601,"message":"Not found"})");

  outcome = CdpOutcomeOf(nullptr);
  EXPECT_FALSE(outcome.ok);
  std::optional<base::DictValue> closed =
      base::JSONReader::ReadDict(outcome.json, base::JSON_PARSE_RFC);
  ASSERT_TRUE(closed);
  EXPECT_TRUE(closed->FindString("message"));
}

}
}
