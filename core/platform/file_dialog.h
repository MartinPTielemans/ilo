#ifndef BROWSER_CORE_PLATFORM_FILE_DIALOG_H_
#define BROWSER_CORE_PLATFORM_FILE_DIALOG_H_

#include <memory>

#include "browser_core/public/browser_core.h"
#include "ui/gfx/native_ui_types.h"
#include "ui/shell_dialogs/select_file_dialog.h"

namespace browser_core::platform {

class FileDialogCloser {
 public:
  virtual ~FileDialogCloser() = default;
};

std::unique_ptr<FileDialogCloser> EndFileDialog(ui::SelectFileDialog& dialog,
                                                gfx::NativeWindow owner,
                                                bc_id field);

}

#endif
