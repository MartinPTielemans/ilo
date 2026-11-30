#ifndef BROWSER_CORE_PDF_READ_WAIT_H_
#define BROWSER_CORE_PDF_READ_WAIT_H_

#include <cstdint>
#include <vector>

#include "base/functional/callback.h"
#include "base/memory/read_only_shared_memory_region.h"
#include "base/memory/weak_ptr.h"
#include "base/time/time.h"
#include "base/timer/timer.h"
#include "browser_core/pdf_reader.mojom.h"
#include "mojo/public/cpp/bindings/pending_remote.h"
#include "mojo/public/cpp/bindings/remote.h"

namespace browser_core {

inline constexpr base::TimeDelta kPdfReadDeadline = base::Seconds(60);

enum class PdfReadTime { kInTime, kTimedOut };

class PdfReadWait {
 public:
  using Done = base::OnceCallback<void(PdfReadTime time,
                                       mojom::PdfReadResult result,
                                       int32_t page_count,
                                       std::vector<mojom::PdfPagePtr> pages)>;

  PdfReadWait(mojo::PendingRemote<mojom::PdfReader> reader,
              base::ReadOnlySharedMemoryRegion pdf,
              int first,
              int count,
              Done done);
  PdfReadWait(const PdfReadWait&) = delete;
  PdfReadWait& operator=(const PdfReadWait&) = delete;
  ~PdfReadWait();

 private:
  void Answer(PdfReadTime time,
              mojom::PdfReadResult result,
              int32_t page_count,
              std::vector<mojom::PdfPagePtr> pages);
  void Answered(mojom::PdfReadResult result,
                int32_t page_count,
                std::vector<mojom::PdfPagePtr> pages);
  void Broken();
  void TimedOut();

  mojo::Remote<mojom::PdfReader> reader_;
  base::OneShotTimer deadline_;
  Done done_;
  base::WeakPtrFactory<PdfReadWait> weak_{this};
};

}

#endif
