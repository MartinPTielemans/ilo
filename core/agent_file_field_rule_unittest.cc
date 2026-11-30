#include "browser_core/agent_file_field_rule.h"

#include <utility>

#include "testing/gtest/include/gtest/gtest.h"

namespace browser_core {
namespace {

FileFieldFacts Input(std::vector<std::string> attributes) {
  return {"INPUT", std::move(attributes)};
}

FileFieldPlace Shown() {
  return {"F00D", "https://jobs.example"};
}
FileFieldNow Unchanged() {
  FileFieldNow now;
  now.same_document = true;
  now.agents = true;
  now.held = false;
  now.in_page = true;
  now.place = Shown();
  now.facts = Input({"type", "file", "name", "resume"});
  return now;
}

TEST(AgentFileFieldRuleTest, APagesDialogIsRefusedOnlyInAnAgentsTabNobodyHolds) {
  EXPECT_FALSE(PageMayOpenFileDialog(true, false));
  EXPECT_TRUE(PageMayOpenFileDialog(true, true));
  EXPECT_TRUE(PageMayOpenFileDialog(false, false));
}

TEST(AgentFileFieldRuleTest, AFileInputMayBeAskedFor) {
  EXPECT_EQ(FileFieldRefusal(Input({"type", "file"})), std::nullopt);
  EXPECT_EQ(FileFieldRefusal(Input({"id", "cv", "type", "FILE"})), std::nullopt);
}

TEST(AgentFileFieldRuleTest, AFolderFieldIsRefusedBeforeTheCard) {
  const std::optional<std::string> refused =
      FileFieldRefusal(Input({"type", "file", "webkitdirectory", ""}));
  ASSERT_TRUE(refused);
  EXPECT_NE(refused->find("hand_off"), std::string::npos);
}

TEST(AgentFileFieldRuleTest, AnythingButAFileInputIsRefused) {
  EXPECT_TRUE(FileFieldRefusal(Input({"type", "text"})));
  EXPECT_TRUE(FileFieldRefusal(Input({})));
  EXPECT_TRUE(FileFieldRefusal({"LABEL", {"for", "cv"}}));
  EXPECT_TRUE(FileFieldRefusal({"BUTTON", {"type", "file"}}));
}

TEST(AgentFileFieldRuleTest, MultipleLetsTheUserPickMore) {
  EXPECT_FALSE(FileFieldTakesMany(Input({"type", "file"})));
  EXPECT_TRUE(FileFieldTakesMany(Input({"type", "file", "multiple", ""})));
}

TEST(AgentFileFieldRuleTest, AcceptListsTheTypesToFilterBy) {
  EXPECT_EQ(
      FileFieldAccepts(Input({"type", "file", "accept", " image/PNG, .PDF ,, bogus,image/*"})),
      (std::vector<std::string>{"image/png", ".pdf", "image/*"}));
  EXPECT_TRUE(FileFieldAccepts(Input({"type", "file"})).empty());
}

TEST(AgentFileFieldRuleTest, TheFilesGoIntoTheFieldTheCardNamed) {
  EXPECT_TRUE(FilesLand(Shown(), Unchanged(), 1));
}

TEST(AgentFileFieldRuleTest, AFieldReplacedSinceTheCardGetsNothing) {
  FileFieldNow now = Unchanged();
  now.in_page = false;
  EXPECT_FALSE(FilesLand(Shown(), now, 1));
}

TEST(AgentFileFieldRuleTest, AFrameNavigatedSinceTheCardGetsNothing) {
  FileFieldNow navigated = Unchanged();
  navigated.same_document = false;
  EXPECT_FALSE(FilesLand(Shown(), navigated, 1));
  FileFieldNow other_origin = Unchanged();
  other_origin.place.origin = "https://elsewhere.example";
  EXPECT_FALSE(FilesLand(Shown(), other_origin, 1));
}

TEST(AgentFileFieldRuleTest, AFieldInAnotherFrameGetsNothing) {
  FileFieldNow now = Unchanged();
  now.place.frame = "BEEF";
  EXPECT_FALSE(FilesLand(Shown(), now, 1));
}

TEST(AgentFileFieldRuleTest, ATabTheUserTookOrThatLeftTheSpaceGetsNothing) {
  FileFieldNow held = Unchanged();
  held.held = true;
  EXPECT_FALSE(FilesLand(Shown(), held, 1));
  FileFieldNow left = Unchanged();
  left.agents = false;
  EXPECT_FALSE(FilesLand(Shown(), left, 1));
}

TEST(AgentFileFieldRuleTest, AFieldThePageChangedGetsNothing) {
  FileFieldNow text = Unchanged();
  text.facts = Input({"type", "text"});
  EXPECT_FALSE(FilesLand(Shown(), text, 1));
  FileFieldNow folder = Unchanged();
  folder.facts = Input({"type", "file", "webkitdirectory", ""});
  EXPECT_FALSE(FilesLand(Shown(), folder, 1));
  EXPECT_FALSE(FilesLand(Shown(), Unchanged(), 2));
  FileFieldNow many = Unchanged();
  many.facts = Input({"type", "file", "multiple", ""});
  EXPECT_TRUE(FilesLand(Shown(), many, 2));
}

TEST(AgentFileFieldRuleTest, AFrameWithNoSiteIsRefused) {
  EXPECT_EQ(FileFieldPlaceRefusal(Shown()), std::nullopt);
  const std::optional<std::string> refused = FileFieldPlaceRefusal({"F00D", "null"});
  ASSERT_TRUE(refused);
  EXPECT_NE(refused->find("hand_off"), std::string::npos);
  EXPECT_TRUE(FileFieldPlaceRefusal({"", "https://jobs.example"}));
  FileFieldNow opaque = Unchanged();
  opaque.place.origin = "null";
  EXPECT_FALSE(FilesLand({"F00D", "null"}, opaque, 1));
}

DocumentChild Child(int type,
                    std::string name,
                    std::string frame = "",
                    bool holds = false,
                    std::string local_name = "") {
  return {type, std::move(name), std::move(local_name), std::move(frame), holds};
}

TEST(AgentFileFieldRuleTest, TheFrameIsTheDocumentsOwn) {
  const DocumentChild doctype = Child(10, "html");
  EXPECT_EQ(DocumentFrame({doctype, Child(1, "HTML", "F00D")}), "F00D");
  EXPECT_EQ(DocumentFrame({Child(8, "#comment"), Child(1, "svg", "F00D")}), "F00D");
  for (const char* owner : {"IFRAME", "frame", "Object", "EMBED", "fencedframe"}) {
    EXPECT_EQ(DocumentFrame({doctype, Child(1, owner, "BEEF")}), "");
  }
  EXPECT_EQ(DocumentFrame({Child(1, "x-root", "BEEF", true)}), "");
  EXPECT_EQ(DocumentFrame({Child(1, "h:iframe", "BEEF", false, "iframe")}), "");
  EXPECT_EQ(DocumentFrame({Child(10, "html", "F00D")}), "");
  EXPECT_EQ(DocumentFrame({}), "");
}

TEST(AgentFileFieldRuleTest, NoFilesAreNoPick) {
  EXPECT_FALSE(FilesLand(Shown(), Unchanged(), 0));
}

FileFieldPutNow Puttable() {
  FileFieldPutNow now;
  now.same_document = true;
  now.origin = Shown().origin;
  now.agents = true;
  now.held = false;
  return now;
}

TEST(AgentFileFieldRuleTest, TheAppsFilesGoOnlyIntoTheFieldAsDescribed) {
  EXPECT_TRUE(MayPutFiles(Shown(), Puttable(), 1));

  FileFieldPutNow elsewhere = Puttable();
  elsewhere.origin = "https://other.example";
  EXPECT_FALSE(MayPutFiles(Shown(), elsewhere, 1));

  FileFieldPutNow navigated = Puttable();
  navigated.same_document = false;
  EXPECT_FALSE(MayPutFiles(Shown(), navigated, 1));

  FileFieldPutNow held = Puttable();
  held.held = true;
  EXPECT_FALSE(MayPutFiles(Shown(), held, 1));

  FileFieldPutNow left = Puttable();
  left.agents = false;
  EXPECT_FALSE(MayPutFiles(Shown(), left, 1));

  EXPECT_FALSE(MayPutFiles(Shown(), Puttable(), 0));
  EXPECT_FALSE(MayPutFiles(Shown(), Puttable(), 2));
  FileFieldPutNow many = Puttable();
  many.many = true;
  EXPECT_TRUE(MayPutFiles(Shown(), many, 2));
}

TEST(AgentFileFieldRuleTest, TheAppsFilesNeverGoIntoAFrameWithNoSite) {
  FileFieldPutNow opaque = Puttable();
  opaque.origin = "null";
  EXPECT_FALSE(MayPutFiles({"F00D", "null"}, opaque, 1));
}

}
}
