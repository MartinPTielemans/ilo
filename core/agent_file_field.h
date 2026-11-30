#ifndef BROWSER_CORE_AGENT_FILE_FIELD_H_
#define BROWSER_CORE_AGENT_FILE_FIELD_H_

#include <cstdint>
#include <memory>
#include <string>
#include <vector>

#include "base/memory/raw_ptr.h"
#include "browser_core/agent_file_field_rule.h"
#include "browser_core/public/browser_core.h"
#include "content/public/browser/weak_document_ptr.h"
#include "ui/shell_dialogs/select_file_dialog.h"

namespace content {
class RenderFrameHost;
class WebContents;
}

namespace browser_core {

class AgentFileField {
 public:
  AgentFileField(const AgentFileField&) = delete;
  AgentFileField& operator=(const AgentFileField&) = delete;
  ~AgentFileField();

  static bc_id Shown(bc_id tab,
                     int64_t element,
                     content::RenderFrameHost& frame,
                     FileFieldPlace place,
                     bool many,
                     std::vector<std::string> accepts);
  static bool Choose(bc_id field, bc_id window);
  static void Drop(bc_id field);
  static bool Put(bc_id field, std::vector<std::string> files);
  static void TabEnded(bc_id tab);

  static bool PageMayOpen(content::WebContents* contents, int kind);
  static void PageChose(content::WebContents* contents, bool any);

 private:
  AgentFileField(bc_id tab,
                 std::string agent,
                 int64_t element,
                 content::WeakDocumentPtr document,
                 FileFieldPlace place,
                 bool many,
                 std::vector<std::string> accepts);

  class DialogRun;

  static void Picked(bc_id id, std::vector<std::string> files);
  static void Checked(bc_id id, std::vector<std::string> files, bool folder);
  static bool Lands(bc_id id, size_t count, const FileFieldNow& read);
  static void End(bc_id id, int result, int count);

  const bc_id tab_;
  const std::string agent_;
  const int64_t element_;
  const content::WeakDocumentPtr document_;
  const FileFieldPlace place_;
  const bool many_;
  const std::vector<std::string> accepts_;
  bc_id window_ = 0;
  raw_ptr<DialogRun> run_ = nullptr;
  bool asked_ = false;
};

}

#endif
