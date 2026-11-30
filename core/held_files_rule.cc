#include "browser_core/held_files_rule.h"

namespace browser_core {

bool TellsHeldFilesChosen(bool held, bool any) {
  return held && any;
}

}
