#include "browser_core/platform/file_dialog.h"

namespace browser_core::platform {

std::unique_ptr<FileDialogCloser> EndFileDialog(ui::SelectFileDialog& dialog,
                                                gfx::NativeWindow owner,
                                                bc_id field) {
  dialog.ListenerDestroyed();
  return nullptr;
}

}
