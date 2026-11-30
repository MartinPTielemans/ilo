#ifndef BROWSER_CORE_WITHHELD_FIELDS_H_
#define BROWSER_CORE_WITHHELD_FIELDS_H_

#include <optional>
#include <string>
#include <string_view>
#include <vector>

#include "base/values.h"
#include "ui/gfx/geometry/rect.h"
#include "ui/gfx/geometry/rect_f.h"

class SkBitmap;

namespace browser_core {

enum class SecretKind { kNone = 0, kCard = 1, kCode = 2, kOther = 3 };

struct FieldFacts {
  std::u16string value;
  bool secret = false;
  SecretKind kind = SecretKind::kNone;
  bool autofilled = false;
  bool fixed = false;
  bool select = false;
  std::optional<std::u16string> markup;
  std::optional<std::u16string> typed;
};

enum class Seen {
  kEmpty,
  kValue,
  kFilled,
  kChanged,
};
Seen SeenOf(const FieldFacts& field);

bool CouldShow(const FieldFacts& field);

bool Described(const FieldFacts& field);

bool Withheld(const FieldFacts& field);

enum class Hatched { kWithheld, kEveryValue };
bool Hatches(const FieldFacts& field, Hatched hatched);

SecretKind SecretKindOf(std::string_view autocomplete);

bool SecretAutocomplete(std::string_view autocomplete);

struct FieldKind {
  bool password = false;
  bool secret = false;
  SecretKind kind = SecretKind::kNone;
};
FieldKind KindOf(const std::optional<std::string>& type,
                 const std::optional<std::string>& autocomplete);

void TellKinds(base::DictValue& node,
               bool secret,
               bool autofilled,
               SecretKind kind = SecretKind::kNone);

gfx::RectF IntoParent(const gfx::RectF& box, const gfx::RectF& frame);

gfx::Rect InPicture(const gfx::RectF& box,
                    float zoom,
                    const gfx::Rect& source,
                    const gfx::Size& picture);

void Hatch(SkBitmap& picture, const std::vector<gfx::Rect>& boxes, float scale);

}

#endif
