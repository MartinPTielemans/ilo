#ifndef BROWSER_CORE_PDF_READS_H_
#define BROWSER_CORE_PDF_READS_H_

#include <cstddef>
#include <cstdint>
#include <string_view>

#include "base/containers/span.h"
#include "browser_core/public/browser_core.h"

namespace browser_core {

bc_id StartPdfRead(base::span<const uint8_t> bytes, int first, int count);
std::string_view PdfPageText(bc_id read, int index);
base::span<const uint8_t> PdfPagePicture(bc_id read, int index);
void DropPdfRead(bc_id read);

}

#endif
