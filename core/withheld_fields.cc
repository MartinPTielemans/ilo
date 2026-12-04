#include "browser_core/withheld_fields.h"

#include <algorithm>

#include "base/strings/string_split.h"
#include "base/strings/string_util.h"
#include "third_party/skia/include/core/SkBitmap.h"
#include "third_party/skia/include/core/SkCanvas.h"
#include "third_party/skia/include/core/SkColor.h"
#include "third_party/skia/include/core/SkPaint.h"
#include "third_party/skia/include/core/SkRect.h"
#include "ui/gfx/geometry/rect_conversions.h"

namespace browser_core {

namespace {

constexpr float kStripe = 2;
constexpr float kPeriod = 9;

constexpr SkColor kGround = SkColorSetRGB(0xC8, 0xC8, 0xC8);
constexpr SkColor kStripeColor = SkColorSetRGB(0xA6, 0xA6, 0xA6);

}

Seen SeenOf(const FieldFacts& field) {
  if (field.value.empty()) {
    return Seen::kEmpty;
  }
  if (field.secret || field.autofilled) {
    return Seen::kFilled;
  }
  if ((field.typed && *field.typed == field.value) || field.fixed ||
      (field.select && field.markup == field.value)) {
    return Seen::kValue;
  }
  return field.typed ? Seen::kChanged : Seen::kFilled;
}

bool CouldShow(const FieldFacts& field) {
  return !field.value.empty() && !field.secret && !field.autofilled &&
         (field.typed || field.fixed || field.select);
}

bool Described(const FieldFacts& field) {
  return CouldShow(field) || (field.select && !field.secret && !field.autofilled);
}

bool Withheld(const FieldFacts& field) {
  const Seen seen = SeenOf(field);
  return seen == Seen::kFilled || seen == Seen::kChanged;
}

bool Hatches(const FieldFacts& field, Hatched hatched) {
  return hatched == Hatched::kEveryValue ? !field.value.empty() : Withheld(field);
}

SecretKind SecretKindOf(std::string_view autocomplete) {
  SecretKind kind = SecretKind::kNone;
  for (std::string_view token :
       base::SplitStringPiece(autocomplete, base::kWhitespaceASCII, base::TRIM_WHITESPACE,
                              base::SPLIT_WANT_NONEMPTY)) {
    if (base::StartsWith(token, "cc-", base::CompareCase::INSENSITIVE_ASCII)) {
      return SecretKind::kCard;
    }
    if (base::EqualsCaseInsensitiveASCII(token, "one-time-code")) {
      kind = SecretKind::kCode;
    } else if (kind == SecretKind::kNone &&
               base::EndsWith(token, "password", base::CompareCase::INSENSITIVE_ASCII)) {
      kind = SecretKind::kOther;
    }
  }
  return kind;
}

bool SecretAutocomplete(std::string_view autocomplete) {
  return SecretKindOf(autocomplete) != SecretKind::kNone;
}

FieldKind KindOf(const std::optional<std::string>& type,
                 const std::optional<std::string>& autocomplete) {
  const bool password = type && base::EqualsCaseInsensitiveASCII(*type, "password");
  const SecretKind kind = autocomplete ? SecretKindOf(*autocomplete) : SecretKind::kNone;
  return {password, password || kind != SecretKind::kNone, password ? SecretKind::kNone : kind};
}

void TellKinds(base::DictValue& node, bool secret, bool autofilled, SecretKind kind) {
  node.Set("secret", secret);
  node.Set("autofilled", autofilled);
  if (secret && kind != SecretKind::kNone) {
    node.Set("secret_kind", static_cast<int>(kind));
  }
}

gfx::RectF IntoParent(const gfx::RectF& box, const gfx::RectF& frame) {
  gfx::RectF seen = box;
  seen.Intersect(gfx::RectF(frame.size()));
  seen.Offset(frame.OffsetFromOrigin());
  return seen;
}

gfx::Rect InPicture(const gfx::RectF& box,
                    float zoom,
                    const gfx::Rect& source,
                    const gfx::Size& picture) {
  if (box.IsEmpty() || source.IsEmpty() || picture.IsEmpty()) {
    return gfx::Rect();
  }
  gfx::RectF in_view = gfx::ScaleRect(box, zoom);
  in_view.Offset(-source.OffsetFromOrigin());
  gfx::Rect pixels = gfx::ToEnclosingRect(
      gfx::ScaleRect(in_view, static_cast<float>(picture.width()) / source.width(),
                     static_cast<float>(picture.height()) / source.height()));
  if (pixels.IsEmpty()) {
    return gfx::Rect();
  }
  pixels.Outset(1);
  pixels.Intersect(gfx::Rect(picture));
  return pixels;
}

void Hatch(SkBitmap& picture, const std::vector<gfx::Rect>& boxes, float scale) {
  SkCanvas canvas(picture);
  const float period = std::max(kPeriod * scale, 3.f);
  for (const gfx::Rect& box : boxes) {
    if (box.IsEmpty()) {
      continue;
    }
    canvas.save();
    canvas.clipRect(
        SkRect::Make(SkIRect::MakeXYWH(box.x(), box.y(), box.width(), box.height())));
    canvas.drawColor(kGround);
    SkPaint stripe;
    stripe.setColor(kStripeColor);
    stripe.setAntiAlias(true);
    stripe.setStrokeWidth(std::max(kStripe * scale, 1.f));
    const float top = static_cast<float>(box.y());
    const float bottom = static_cast<float>(box.bottom());
    const float height = bottom - top;
    const float right = static_cast<float>(box.right());
    for (float x = static_cast<float>(box.x()) - height; x < right + period; x += period) {
      canvas.drawLine(x, bottom, x + height, top, stripe);
    }
    canvas.restore();
  }
}

}
