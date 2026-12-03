#include "browser_core/cdp_values.h"

#include <optional>
#include <string>
#include <utility>
#include <vector>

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

std::vector<int> FieldsInside(const base::DictValue& node) {
  std::vector<int> ids;
  for (const base::DictValue* field : CdpTypingFieldsInside(node)) {
    ids.push_back(field->FindInt("backendNodeId").value_or(0));
  }
  return ids;
}

base::DictValue Wrapper(base::ListValue children) {
  return Element("DIV", 1, {"role", "combobox"}, std::move(children));
}

TEST(CdpValuesTest, TextFieldsAndEditingHostsTakeText) {
  EXPECT_TRUE(CdpTakesText(Element("INPUT", 1, {"role", "combobox"})));
  EXPECT_TRUE(CdpTakesText(Element("input", 1, {"type", "Search"})));
  EXPECT_TRUE(CdpTakesText(Element("INPUT", 1, {"type", "password"})));
  EXPECT_TRUE(CdpTakesText(Element("INPUT", 1, {"type", "date"})));
  EXPECT_TRUE(CdpTakesText(Element("TEXTAREA", 1, {})));
  for (const char* editable : {"", "true", "TRUE", "plaintext-only", "Plaintext-Only"}) {
    EXPECT_TRUE(CdpTakesText(Element("DIV", 1, {"contenteditable", editable}))) << editable;
  }
}

TEST(CdpValuesTest, ButtonsChoicesAndOtherElementsTakeNoText) {
  for (const char* type :
       {"hidden", "checkbox", "radio", "button", "submit", "reset", "image", "file", "range",
        "COLOR"}) {
    EXPECT_FALSE(CdpTakesText(Element("INPUT", 1, {"type", type}))) << type;
  }
  for (const char* editable : {"false", "FALSE", "yes", "inherit", "caret"}) {
    EXPECT_FALSE(CdpTakesText(Element("DIV", 1, {"contenteditable", editable}))) << editable;
  }
  EXPECT_FALSE(CdpTakesText(Element("DIV", 1, {"role", "combobox", "tabindex", "0"})));
  EXPECT_FALSE(CdpTakesText(Element("SELECT", 1, {})));
  EXPECT_FALSE(CdpTakesText(base::DictValue().Set("nodeType", 3).Set("nodeName", "#text")));
}

TEST(CdpValuesTest, AComboboxWrappersFieldsComeInDocumentOrder) {
  const base::DictValue wrapper = Wrapper(
      base::ListValue()
          .Append(Element("SPAN", 2, {}))
          .Append(Element("DIV", 3, {},
                          base::ListValue()
                              .Append(Element("INPUT", 4, {"type", "hidden"}))
                              .Append(Element("INPUT", 5, {"type", "search"}))))
          .Append(Element("DIV", 6, {"contenteditable", ""},
                          base::ListValue().Append(Element("INPUT", 7, {}))))
          .Append(Element("INPUT", 8, {"type", "text"})));
  EXPECT_EQ(FieldsInside(wrapper), (std::vector<int>{5, 6, 8}));
}

TEST(CdpValuesTest, AFieldThatCantTakeTypingIsPassedOver) {
  const base::DictValue wrapper =
      Wrapper(base::ListValue()
                  .Append(Element("INPUT", 2, {"disabled", ""}))
                  .Append(Element("INPUT", 3, {"readonly", ""}))
                  .Append(Element("INPUT", 4, {"hidden", ""}))
                  .Append(Element("TEXTAREA", 5, {"inert", ""}))
                  .Append(Element("INPUT", 6, {"aria-hidden", "true"}))
                  .Append(Element("DIV", 7, {"contenteditable", "false"}))
                  .Append(Element("INPUT", 8, {"aria-hidden", "false"})));
  EXPECT_EQ(FieldsInside(wrapper), (std::vector<int>{8}));
}

TEST(CdpValuesTest, HiddenInertAndDisabledSubtreesAreNotSearched) {
  const auto holding = [](const char* name, int id, std::initializer_list<const char*> attributes) {
    return Element(name, id, attributes,
                   base::ListValue().Append(Element("INPUT", id + 1, {"type", "text"})));
  };
  const base::DictValue wrapper =
      Wrapper(base::ListValue()
                  .Append(holding("DIV", 10, {"hidden", "until-found"}))
                  .Append(holding("DIV", 20, {"inert", ""}))
                  .Append(holding("DIV", 30, {"aria-hidden", "TRUE"}))
                  .Append(holding("FIELDSET", 40, {"disabled", ""}))
                  .Append(holding("FIELDSET", 50, {})));
  EXPECT_EQ(FieldsInside(wrapper), (std::vector<int>{51}));
}

TEST(CdpValuesTest, AListboxOrAnotherComboboxInsideIsNotSearched) {
  const base::DictValue wrapper =
      Wrapper(base::ListValue()
                  .Append(Element("UL", 2, {"role", "listbox"},
                                  base::ListValue().Append(Element("INPUT", 3, {}))))
                  .Append(Element("DIV", 4, {"role", "Combobox listbox"},
                                  base::ListValue().Append(Element("INPUT", 5, {}))))
                  .Append(Element("INPUT", 6, {"role", "combobox"}))
                  .Append(Element("DIV", 7, {"role", "group"},
                                  base::ListValue().Append(Element("INPUT", 8, {})))));
  EXPECT_EQ(FieldsInside(wrapper), (std::vector<int>{8}));
}

TEST(CdpValuesTest, AWrappersOpenAndClosedShadowTreesAreSearchedButNotTheBrowsers) {
  for (const char* kind : {"open", "closed"}) {
    const base::DictValue component =
        Element("SEARCH-BOX", 1, {"role", "combobox"})
            .Set("shadowRoots",
                 base::ListValue().Append(ShadowRoot(
                     kind, base::ListValue().Append(Element("INPUT", 2, {"type", "text"})))));
    EXPECT_EQ(FieldsInside(component), (std::vector<int>{2})) << kind;
  }
  base::ListValue inner =
      base::ListValue().Append(Element("DIV", 5, {"contenteditable", "true"}));
  const base::DictValue chooser =
      Element("SELECT", 3, {}, base::ListValue().Append(Element("OPTION", 4, {})))
          .Set("shadowRoots",
               base::ListValue().Append(ShadowRoot("user-agent", std::move(inner))));
  EXPECT_TRUE(FieldsInside(chooser).empty());
}

TEST(CdpValuesTest, APasswordFieldInsideAWrapperIsFoundToBeRefused) {
  const base::DictValue wrapper =
      Wrapper(base::ListValue()
                  .Append(Element("INPUT", 2, {"type", "Password"}))
                  .Append(Element("INPUT", 3, {"type", "text"})));
  EXPECT_EQ(FieldsInside(wrapper), (std::vector<int>{2, 3}));
}

TEST(CdpValuesTest, AnElementWithNoFieldInsideHasNone) {
  const base::DictValue buttons =
      Element("DIV", 1, {"role", "combobox", "tabindex", "0"},
              base::ListValue()
                  .Append(Element("INPUT", 2, {"type", "checkbox"}))
                  .Append(Element("BUTTON", 3, {})));
  EXPECT_TRUE(FieldsInside(buttons).empty());
}

TEST(CdpValuesTest, AReplysIdIsReadFromItsStartWhenItWontParse) {
  EXPECT_EQ(CdpReplyId(R"({"id":42,"result":{"node":[[[[)"), 42);
  EXPECT_EQ(CdpReplyId(R"({"id":7})"), 7);
  EXPECT_EQ(CdpReplyId(R"({"method":"DOM.documentUpdated","params":{}})"), std::nullopt);
  EXPECT_EQ(CdpReplyId(R"({"id":,"result":{}})"), std::nullopt);
  EXPECT_EQ(CdpReplyId(R"({"id":12)"), std::nullopt);
  EXPECT_EQ(CdpReplyId(R"({"id":99999999999,"result":{}})"), std::nullopt);
  EXPECT_EQ(CdpReplyId(""), std::nullopt);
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
