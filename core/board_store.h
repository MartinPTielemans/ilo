#ifndef BROWSER_CORE_BOARD_STORE_H_
#define BROWSER_CORE_BOARD_STORE_H_

#include <cstdint>
#include <memory>
#include <optional>
#include <string>
#include <string_view>
#include <vector>

#include "base/containers/span.h"
#include "base/files/file.h"
#include "base/files/file_path.h"
#include "crypto/hash.h"

namespace browser_core::board {

inline constexpr size_t kSlice = 256 * 1024;
inline constexpr uint64_t kMaxFile = 50 * 1024 * 1024;
inline constexpr uint64_t kMaxBoardJson = 4 * 1024 * 1024;
inline constexpr uint64_t kMaxThumb = 4 * 1024 * 1024;
inline constexpr size_t kMaxArrived = 100;

bool IsBoardId(std::string_view id);

enum class Image { kNone, kPng, kJpeg, kGif, kWebp };

Image Sniff(base::span<const uint8_t> head);

std::string FileName(std::string_view hash, Image image);

Image FileImage(std::string_view name);

const char* MimeType(Image image);

base::FilePath BoardsDir(const base::FilePath& profile_dir);

base::FilePath BoardDir(const base::FilePath& profile_dir, std::string_view id);

bool SaveBoardJson(const base::FilePath& board, std::string_view json);

bool SaveThumb(const base::FilePath& board, base::span<const uint8_t> png);

std::optional<std::string> AddFile(const base::FilePath& board, base::span<const uint8_t> bytes);

std::optional<std::string> AddArrival(const base::FilePath& board, base::span<const uint8_t> bytes);

bool Arrive(const base::FilePath& board, std::string_view name);

std::vector<std::string> Arrived(const base::FilePath& board);

bool TakeArrived(const base::FilePath& board, const std::vector<std::string>& names);

class FileAdd {
 public:
  static std::unique_ptr<FileAdd> Start(const base::FilePath& board, uint64_t size);

  FileAdd(const FileAdd&) = delete;
  FileAdd& operator=(const FileAdd&) = delete;
  ~FileAdd();

  bool Append(base::span<const uint8_t> bytes);

  std::optional<std::string> Finish();

 private:
  FileAdd(base::FilePath files, base::FilePath temp, base::File file, uint64_t size);
  void Fail();

  const base::FilePath files_;
  base::FilePath temp_;
  base::File file_;
  const uint64_t size_;
  uint64_t written_ = 0;
  Image image_ = Image::kNone;
  crypto::hash::Hasher hasher_{crypto::hash::kSha256};
  bool failed_ = false;
};

}

#endif
