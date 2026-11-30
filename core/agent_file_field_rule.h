#ifndef BROWSER_CORE_AGENT_FILE_FIELD_RULE_H_
#define BROWSER_CORE_AGENT_FILE_FIELD_RULE_H_

#include <cstddef>
#include <optional>
#include <string>
#include <vector>

namespace browser_core {

bool PageMayOpenFileDialog(bool agents, bool held);

struct FileFieldFacts {
  std::string name;
  std::vector<std::string> attributes;
};

std::optional<std::string> FileFieldRefusal(const FileFieldFacts& field);
bool FileFieldTakesMany(const FileFieldFacts& field);
std::vector<std::string> FileFieldAccepts(const FileFieldFacts& field);

struct FileFieldPlace {
  std::string frame;
  std::string origin;
};

struct DocumentChild {
  int type = 0;
  std::string name;
  std::string local_name;
  std::string frame;
  bool holds_document = false;
};

std::string DocumentFrame(const std::vector<DocumentChild>& children);

std::optional<std::string> FileFieldPlaceRefusal(const FileFieldPlace& place);

struct FileFieldNow {
  bool same_document = false;
  bool agents = false;
  bool held = false;
  bool in_page = false;
  FileFieldPlace place;
  FileFieldFacts facts;
};

bool FilesLand(const FileFieldPlace& shown, const FileFieldNow& now, size_t count);

struct FileFieldPutNow {
  bool same_document = false;
  std::string origin;
  bool agents = false;
  bool held = false;
  bool many = false;
};

bool MayPutFiles(const FileFieldPlace& shown, const FileFieldPutNow& now, size_t count);

}

#endif
