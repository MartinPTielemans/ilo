#ifndef BROWSER_CORE_PDF_READ_H_
#define BROWSER_CORE_PDF_READ_H_

#include <cstdint>
#include <string>
#include <string_view>
#include <vector>

#include "base/containers/span.h"
#include "ui/gfx/geometry/size.h"

namespace browser_core {

inline constexpr int kMostPdfPages = 30;

enum class PdfResult { kRead, kLocked, kBroken };

struct PdfPageRead {
  std::string text;
  std::vector<uint8_t> picture;
};

struct PdfRead {
  PdfResult result = PdfResult::kBroken;
  int page_count = 0;
  std::vector<PdfPageRead> pages;
};

PdfRead ReadPdf(base::span<const uint8_t> bytes, int first, int count);

bool PageWantsPicture(std::u16string_view text);

gfx::Size PdfPictureSize(float width, float height);

}

#endif
