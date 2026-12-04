#include "browser_core/withheld_fields.h"

#include <algorithm>
#include <cstdint>
#include <iterator>
#include <optional>
#include <string>
#include <vector>

#include "base/strings/string_util.h"
#include "base/values.h"
#include "testing/gtest/include/gtest/gtest.h"
#include "third_party/skia/include/core/SkBitmap.h"
#include "third_party/skia/include/core/SkColor.h"
#include "ui/gfx/geometry/rect_conversions.h"

namespace browser_core {
namespace {

FieldFacts Holding(std::u16string value) {
  FieldFacts field;
  field.value = std::move(value);
  return field;
}

TEST(WithheldFieldsTest, WhatTheAgentSees) {
  FieldFacts typed = Holding(u"Ada");
  typed.typed = u"Ada";
  EXPECT_FALSE(Withheld(typed));

  EXPECT_EQ(SeenOf(typed), Seen::kValue);

  FieldFacts edited = Holding(u"Ada Lovelace");
  edited.typed = u"Ada";
  EXPECT_TRUE(Withheld(edited));
  EXPECT_EQ(SeenOf(edited), Seen::kChanged);

  EXPECT_TRUE(Withheld(Holding(u"ada@example.com")));
  EXPECT_EQ(SeenOf(Holding(u"ada@example.com")), Seen::kFilled);

  FieldFacts autofilled = Holding(u"Ada");
  autofilled.autofilled = true;
  autofilled.typed = u"Ada";
  autofilled.markup = u"Ada";
  EXPECT_TRUE(Withheld(autofilled));
  EXPECT_EQ(SeenOf(autofilled), Seen::kFilled);

  FieldFacts page_default = Holding(u"Netherlands");
  page_default.select = true;
  page_default.markup = u"Netherlands";
  EXPECT_FALSE(Withheld(page_default));
  EXPECT_EQ(SeenOf(page_default), Seen::kValue);

  FieldFacts copied = Holding(u"ada@example.com");
  copied.markup = u"ada@example.com";
  EXPECT_TRUE(Withheld(copied));
  EXPECT_EQ(SeenOf(copied), Seen::kFilled);

  FieldFacts fixed = Holding(u"Order 1234");
  fixed.fixed = true;
  EXPECT_FALSE(Withheld(fixed));
  EXPECT_EQ(SeenOf(fixed), Seen::kValue);

  FieldFacts restored = Holding(u"Netherlands");
  restored.select = true;
  restored.markup = u"Netherlands";
  restored.typed = u"Belgium";
  EXPECT_EQ(SeenOf(restored), Seen::kValue);

  FieldFacts shown_password = Holding(u"hunter2");
  shown_password.secret = true;
  shown_password.typed = u"hunter2";
  shown_password.markup = u"hunter2";
  shown_password.fixed = true;
  EXPECT_TRUE(Withheld(shown_password));
  EXPECT_EQ(SeenOf(shown_password), Seen::kFilled);
  shown_password.value = u"hunter3";
  EXPECT_EQ(SeenOf(shown_password), Seen::kFilled);
  EXPECT_TRUE(SecretAutocomplete("current-password"));
  EXPECT_TRUE(SecretAutocomplete("section-login New-Password"));
  EXPECT_TRUE(SecretAutocomplete("cc-number"));
  EXPECT_TRUE(SecretAutocomplete("section-pay billing CC-CSC"));
  EXPECT_TRUE(SecretAutocomplete("one-time-code"));
  EXPECT_FALSE(SecretAutocomplete("email"));
  EXPECT_FALSE(SecretAutocomplete("off"));
  EXPECT_FALSE(SecretAutocomplete("username"));

  EXPECT_FALSE(Withheld(Holding(u"")));
  EXPECT_EQ(SeenOf(Holding(u"")), Seen::kEmpty);
}

TEST(WithheldFieldsTest, AFieldsKindIsItsMarkups) {
  EXPECT_TRUE(KindOf("password", std::nullopt).password);
  EXPECT_TRUE(KindOf("PassWord", std::nullopt).secret);
  for (const char* autocomplete :
       {"cc-number", "cc-csc", "CC-EXP", "cc-exp-month", "one-time-code", "new-password"}) {
    const FieldKind kind = KindOf("text", std::string(autocomplete));
    EXPECT_FALSE(kind.password) << autocomplete;
    EXPECT_TRUE(kind.secret) << autocomplete;
  }
  EXPECT_FALSE(KindOf(std::nullopt, std::nullopt).secret);
  EXPECT_FALSE(KindOf("email", std::string("email")).secret);
  EXPECT_FALSE(KindOf("tel", std::string("off")).password);
}

TEST(WithheldFieldsTest, ASecretsKindIsItsAutocompletes) {
  EXPECT_EQ(KindOf("text", std::string("cc-number")).kind, SecretKind::kCard);
  EXPECT_EQ(KindOf("tel", std::string("section-pay billing CC-CSC")).kind, SecretKind::kCard);
  EXPECT_EQ(KindOf("text", std::string("cc-exp-month")).kind, SecretKind::kCard);
  EXPECT_EQ(KindOf("text", std::string("one-time-code")).kind, SecretKind::kCode);
  EXPECT_TRUE(KindOf("text", std::string("one-time-code")).secret);
  EXPECT_EQ(KindOf("text", std::string("current-password")).kind, SecretKind::kOther);
  EXPECT_EQ(SecretKindOf("one-time-code cc-number"), SecretKind::kCard);
  EXPECT_EQ(SecretKindOf("new-password one-time-code"), SecretKind::kCode);

  const FieldKind password = KindOf("password", std::string("current-password"));
  EXPECT_TRUE(password.password);
  EXPECT_EQ(password.kind, SecretKind::kNone);
  EXPECT_EQ(KindOf("password", std::string("one-time-code")).kind, SecretKind::kNone);

  const FieldKind plain = KindOf("text", std::nullopt);
  EXPECT_FALSE(plain.secret);
  EXPECT_EQ(plain.kind, SecretKind::kNone);
  EXPECT_EQ(KindOf("email", std::string("email")).kind, SecretKind::kNone);
  EXPECT_EQ(SecretKindOf(""), SecretKind::kNone);
}

TEST(WithheldFieldsTest, TheAppIsToldASecretsKind) {
  base::DictValue card;
  TellKinds(card, true, false, SecretKind::kCard);
  EXPECT_EQ(card.FindInt("secret_kind"), 1);
  EXPECT_EQ(card.size(), 3u);

  base::DictValue code;
  TellKinds(code, true, true, SecretKind::kCode);
  EXPECT_EQ(code.FindInt("secret_kind"), 2);

  base::DictValue other;
  TellKinds(other, true, false, SecretKind::kOther);
  EXPECT_EQ(other.FindInt("secret_kind"), 3);

  base::DictValue password;
  TellKinds(password, true, false);
  EXPECT_FALSE(password.FindInt("secret_kind"));

  base::DictValue plain;
  TellKinds(plain, false, false, SecretKind::kCard);
  EXPECT_FALSE(plain.FindInt("secret_kind"));
}

TEST(WithheldFieldsTest, TheAppIsToldYesOrNoOfATextField) {
  base::DictValue plain = base::DictValue().Set("holds", "Ada");
  TellKinds(plain, false, false);
  EXPECT_EQ(plain.FindBool("secret"), false);
  EXPECT_EQ(plain.FindBool("autofilled"), false);
  EXPECT_EQ(*plain.FindString("holds"), "Ada");
  EXPECT_EQ(plain.size(), 3u);

  base::DictValue card = base::DictValue().Set("contents", "filled");
  TellKinds(card, true, false);
  EXPECT_EQ(card.FindBool("secret"), true);
  EXPECT_EQ(card.FindBool("autofilled"), false);

  base::DictValue filled = base::DictValue().Set("contents", "filled");
  TellKinds(filled, false, true);
  EXPECT_EQ(filled.FindBool("secret"), false);
  EXPECT_EQ(filled.FindBool("autofilled"), true);
  EXPECT_EQ(*filled.FindString("contents"), "filled");
}

TEST(WithheldFieldsTest, OnlyAFieldThatMayShowIsDescribed) {
  FieldFacts typed = Holding(u"Ada");
  typed.typed = u"Ada";
  FieldFacts fixed = Holding(u"Order 1234");
  fixed.fixed = true;
  FieldFacts select = Holding(u"Netherlands");
  select.select = true;
  for (const FieldFacts& field : {typed, fixed, select}) {
    EXPECT_TRUE(CouldShow(field));
  }
  FieldFacts password = typed;
  password.secret = true;
  FieldFacts autofilled = select;
  autofilled.autofilled = true;
  FieldFacts empty = select;
  empty.value.clear();
  for (const FieldFacts& field : {Holding(u"ada@example.com"), password, autofilled, empty}) {
    EXPECT_FALSE(CouldShow(field));
  }
}

TEST(WithheldFieldsTest, EveryListIsReadForItsKind) {
  FieldFacts list = Holding(u"12");
  list.select = true;
  FieldFacts empty = list;
  empty.value.clear();
  FieldFacts typed = Holding(u"Ada");
  typed.typed = u"Ada";
  for (const FieldFacts& field : {list, empty, typed}) {
    EXPECT_TRUE(Described(field));
  }
  FieldFacts secret = list;
  secret.secret = true;
  FieldFacts autofilled = empty;
  autofilled.autofilled = true;
  for (const FieldFacts& field : {secret, autofilled, Holding(u"ada@example.com")}) {
    EXPECT_FALSE(Described(field));
  }
}

TEST(WithheldFieldsTest, PointsPictureHatchesEveryValue) {
  FieldFacts page_default = Holding(u"Netherlands");
  page_default.select = true;
  page_default.markup = u"Netherlands";
  FieldFacts fixed = Holding(u"Order 1234");
  fixed.fixed = true;
  FieldFacts typed = Holding(u"Ada");
  typed.typed = u"Ada";
  for (const FieldFacts& field : {page_default, fixed, typed}) {
    EXPECT_FALSE(Hatches(field, Hatched::kWithheld));
    EXPECT_TRUE(Hatches(field, Hatched::kEveryValue));
  }
  EXPECT_TRUE(Hatches(Holding(u"ada@example.com"), Hatched::kWithheld));
  EXPECT_FALSE(Hatches(Holding(u""), Hatched::kEveryValue));
}

TEST(WithheldFieldsTest, AFieldInAFrameIsCutToTheFrame) {
  const gfx::RectF frame(100, 200, 300, 150);
  EXPECT_EQ(IntoParent(gfx::RectF(10, 20, 50, 30), frame), gfx::RectF(110, 220, 50, 30));
  EXPECT_EQ(IntoParent(gfx::RectF(10, 135, 50, 30), frame), gfx::RectF(110, 335, 50, 15));
  EXPECT_TRUE(IntoParent(gfx::RectF(10, -60, 50, 30), frame).IsEmpty());
}

TEST(WithheldFieldsTest, ItsBoxInThePicture) {
  const gfx::Rect view(800, 600);
  const gfx::Size picture(800, 600);
  EXPECT_EQ(InPicture(gfx::RectF(10, 580, 100, 40), 1, view, picture),
            gfx::Rect(9, 579, 102, 21));
  EXPECT_EQ(InPicture(gfx::RectF(10, -20, 100, 40), 1, view, picture), gfx::Rect(9, 0, 102, 21));
  EXPECT_EQ(InPicture(gfx::RectF(10, 20, 100, 40), 1, view, gfx::Size(1600, 1200)),
            gfx::Rect(19, 39, 202, 82));
  EXPECT_EQ(InPicture(gfx::RectF(10.5f, 20, 100, 40.2f), 1.25f, view, gfx::Size(1600, 1200)),
            gfx::Rect(25, 49, 253, 103));
  const gfx::Rect area(100, 200, 200, 100);
  EXPECT_EQ(InPicture(gfx::RectF(110, 220, 50, 30), 1, area, gfx::Size(400, 200)),
            gfx::Rect(19, 39, 102, 62));
  EXPECT_EQ(InPicture(gfx::RectF(250, 280, 100, 40), 1, area, gfx::Size(400, 200)),
            gfx::Rect(299, 159, 101, 41));
  EXPECT_TRUE(InPicture(gfx::RectF(10, 20, 50, 30), 1, area, gfx::Size(400, 200)).IsEmpty());
}

TEST(WithheldFieldsTest, TheHatchHidesTheText) {
  for (const int scale : {1, 2}) {
    SkBitmap picture;
    picture.allocN32Pixels(200 * scale, 100 * scale);
    picture.eraseColor(SK_ColorWHITE);
    const gfx::Rect box(20 * scale, 20 * scale, 120 * scale, 30 * scale);
    picture.erase(SK_ColorRED, SkIRect::MakeXYWH(box.x() + 6 * scale, box.y() + 6 * scale,
                                                 60 * scale, box.height() - 12 * scale));
    Hatch(picture, {box}, static_cast<float>(scale));
    int stripes = 0;
    for (int y = 0; y < picture.height(); ++y) {
      for (int x = 0; x < picture.width(); ++x) {
        const SkColor color = picture.getColor(x, y);
        if (!box.Contains(x, y)) {
          ASSERT_EQ(color, SK_ColorWHITE) << x << "," << y;
          continue;
        }
        ASSERT_EQ(SkColorGetR(color), SkColorGetG(color)) << x << "," << y;
        ASSERT_EQ(SkColorGetG(color), SkColorGetB(color)) << x << "," << y;
        stripes += color != SK_ColorWHITE;
      }
    }
    EXPECT_GT(stripes, box.size().GetArea() / 8);
  }
}

TEST(WithheldFieldsTest, TheHatchIsTheSameWhateverTheFieldHolds) {
  for (const int scale : {1, 2}) {
    const gfx::Rect box(20 * scale, 20 * scale, 120 * scale, 30 * scale);
    const auto pictured = [&](SkColor field, SkColor text, int inset) {
      SkBitmap picture;
      picture.allocN32Pixels(200 * scale, 100 * scale);
      picture.eraseColor(SK_ColorWHITE);
      picture.erase(field, SkIRect::MakeXYWH(box.x(), box.y(), box.width(), box.height()));
      picture.erase(text, SkIRect::MakeXYWH(box.x() + inset, box.y() + inset,
                                            box.width() - 2 * inset, box.height() - 2 * inset));
      Hatch(picture, {box}, static_cast<float>(scale));
      return picture;
    };
    const SkBitmap first = pictured(SK_ColorWHITE, SK_ColorRED, 6 * scale);
    const std::vector<SkBitmap> others = {pictured(SK_ColorWHITE, SK_ColorRED, 0),
                                          pictured(SK_ColorWHITE, SK_ColorBLUE, 0),
                                          pictured(SK_ColorBLACK, SK_ColorWHITE, 6 * scale),
                                          pictured(SK_ColorBLACK, SK_ColorWHITE, 0)};
    for (const SkBitmap& other : others) {
      for (int y = 0; y < first.height(); ++y) {
        for (int x = 0; x < first.width(); ++x) {
          ASSERT_EQ(first.getColor(x, y), other.getColor(x, y)) << x << "," << y;
        }
      }
    }
  }
}

class Dice {
 public:
  explicit Dice(uint64_t seed) : seed_(seed) {}

  uint64_t Next() {
    uint64_t z = (seed_ += 0x9e3779b97f4a7c15u);
    z = (z ^ (z >> 30)) * 0xbf58476d1ce4e5b9u;
    z = (z ^ (z >> 27)) * 0x94d049bb133111ebu;
    return z ^ (z >> 31);
  }

  size_t Below(size_t n) { return n ? static_cast<size_t>(Next() % n) : 0; }

  bool OneIn(size_t n) { return Below(n) == 0; }

 private:
  uint64_t seed_;
};

std::vector<FieldFacts> EveryField() {
  const std::vector<std::u16string> values = {u"", u"Ada", u"Bob"};
  const std::vector<std::optional<std::u16string>> sources = {std::nullopt, u"", u"Ada", u"Bob"};
  std::vector<FieldFacts> fields;
  for (const std::u16string& value : values) {
    for (int flags = 0; flags < 16; ++flags) {
      for (const std::optional<std::u16string>& markup : sources) {
        for (const std::optional<std::u16string>& typed : sources) {
          fields.push_back({.value = value,
                            .secret = (flags & 1) != 0,
                            .kind = (flags & 1) ? SecretKind::kOther : SecretKind::kNone,
                            .autofilled = (flags & 2) != 0,
                            .fixed = (flags & 4) != 0,
                            .select = (flags & 8) != 0,
                            .markup = markup,
                            .typed = typed});
        }
      }
    }
  }
  return fields;
}

TEST(WithheldFieldsTest, OnlyAValueFromTheAgentOrThePageIsEverShown) {
  for (const FieldFacts& field : EveryField()) {
    const Seen seen = SeenOf(field);
    const bool from_agent = field.typed == field.value;
    const bool from_page = field.fixed || (field.select && field.markup == field.value);
    EXPECT_EQ(seen == Seen::kValue,
              !field.value.empty() && !field.secret && !field.autofilled &&
                  (from_agent || from_page));
    EXPECT_EQ(seen == Seen::kEmpty, field.value.empty());
    EXPECT_EQ(Withheld(field), !field.value.empty() && seen != Seen::kValue);
    if (seen == Seen::kValue) {
      EXPECT_TRUE(CouldShow(field));
      EXPECT_TRUE(Described(field));
    }
    if (!Described(field)) {
      EXPECT_NE(seen, Seen::kValue);
    }
    if (CouldShow(field)) {
      EXPECT_TRUE(Described(field));
    }
    EXPECT_EQ(Hatches(field, Hatched::kEveryValue), !field.value.empty());
    if (Hatches(field, Hatched::kWithheld)) {
      EXPECT_TRUE(Hatches(field, Hatched::kEveryValue));
    }
    EXPECT_EQ(Hatches(field, Hatched::kWithheld), Withheld(field));
  }
}

TEST(WithheldFieldsTest, ASecretOrAutofilledFieldIsWithheldWhateverElseIsTrueOfIt) {
  for (FieldFacts field : EveryField()) {
    const bool was_withheld = Withheld(field);
    if (field.secret || field.autofilled) {
      EXPECT_EQ(Withheld(field), !field.value.empty());
      EXPECT_FALSE(CouldShow(field));
      EXPECT_FALSE(Described(field));
    }
    for (const bool secret : {false, true}) {
      FieldFacts more = field;
      more.secret = more.secret || secret;
      more.autofilled = more.autofilled || !secret;
      EXPECT_TRUE(!was_withheld || Withheld(more));
      EXPECT_EQ(Withheld(more), !more.value.empty());
    }
    field.secret = true;
    field.kind = SecretKind::kOther;
    EXPECT_EQ(Withheld(field), !field.value.empty());
  }
}

TEST(WithheldFieldsTest, AFieldsKindIsItsTypeOrAnyOfItsAutocompleteTokens) {
  static const char* const kTokens[] = {
      "cc-number", "CC-CSC",   "cc-",     "xcc-number",   "one-time-code", "ONE-TIME-CODE",
      "one-time",  "password", "new-PASSWORD", "passwords", "username",   "email",
      "section-a", "shipping", "webauthn", "off",          "on",         "current-password"};
  static const char* const kSpaces[] = {" ", "\t", "\n", "\f", "\r", "  "};
  static const std::optional<std::string> kTypes[] = {
      std::nullopt, "password", "PassWord", "text", "email", " password", "passwords", ""};
  for (uint64_t seed = 0; seed < 100000; ++seed) {
    Dice dice(seed);
    std::string autocomplete;
    std::vector<std::string> tokens;
    for (size_t count = dice.Below(5); count > 0; --count) {
      tokens.push_back(kTokens[dice.Below(std::size(kTokens))]);
      autocomplete += kSpaces[dice.Below(std::size(kSpaces))] + tokens.back();
    }
    if (dice.OneIn(2)) {
      autocomplete += kSpaces[dice.Below(std::size(kSpaces))];
    }
    const std::optional<std::string>& type = kTypes[dice.Below(std::size(kTypes))];
    const auto any = [&](auto test) { return std::ranges::any_of(tokens, test); };
    const SecretKind expected =
        any([](const std::string& token) {
          return base::StartsWith(token, "cc-", base::CompareCase::INSENSITIVE_ASCII);
        })
            ? SecretKind::kCard
        : any([](const std::string& token) {
            return base::EqualsCaseInsensitiveASCII(token, "one-time-code");
          })
            ? SecretKind::kCode
        : any([](const std::string& token) {
            return base::EndsWith(token, "password", base::CompareCase::INSENSITIVE_ASCII);
          })
            ? SecretKind::kOther
            : SecretKind::kNone;
    EXPECT_EQ(SecretKindOf(autocomplete), expected) << autocomplete;
    EXPECT_EQ(SecretAutocomplete(autocomplete), expected != SecretKind::kNone) << autocomplete;
    const bool password = type && base::EqualsCaseInsensitiveASCII(*type, "password");
    for (const bool has_autocomplete : {false, true}) {
      const FieldKind kind =
          KindOf(type, has_autocomplete ? std::optional<std::string>(autocomplete) : std::nullopt);
      const SecretKind named = has_autocomplete ? expected : SecretKind::kNone;
      EXPECT_EQ(kind.password, password) << autocomplete;
      EXPECT_EQ(kind.secret, password || named != SecretKind::kNone) << autocomplete;
      EXPECT_EQ(kind.kind, password ? SecretKind::kNone : named) << autocomplete;
      base::DictValue told;
      TellKinds(told, kind.secret, false, kind.kind);
      EXPECT_EQ(told.FindBool("secret"), kind.secret);
      EXPECT_EQ(told.FindInt("secret_kind").has_value(),
                kind.secret && kind.kind != SecretKind::kNone);
    }
  }
}

TEST(WithheldFieldsTest, TheHatchCoversTheFieldWhereverTheCopyPutsItAtAnyScale) {
  static const float kScales[] = {1.f, 1.25f, 1.5f, 1.75f, 2.f, 2.25f, 2.5f, 3.f};
  static const float kZooms[] = {0.5f, 0.9f, 1.f, 1.1f, 1.25f, 1.5f, 2.f};
  size_t checked = 0;
  for (uint64_t seed = 0; seed < 20000; ++seed) {
    Dice dice(seed);
    const float scale = kScales[dice.Below(std::size(kScales))];
    const float zoom = kZooms[dice.Below(std::size(kZooms))];
    const int width = 1 + static_cast<int>(dice.Below(dice.OneIn(3) ? 12 : 300));
    const int height = 1 + static_cast<int>(dice.Below(dice.OneIn(3) ? 900 : 300));
    const gfx::Rect source(static_cast<int>(dice.Below(400)), static_cast<int>(dice.Below(400)),
                           width, height);
    const gfx::Rect area = gfx::ScaleToRoundedRect(source, scale);
    if (area.IsEmpty()) {
      continue;
    }
    const gfx::RectF box(static_cast<float>(dice.Below(800)) / 1.7f,
                         static_cast<float>(dice.Below(1400)) / 1.3f,
                         1 + static_cast<float>(dice.Below(300)) / 1.1f,
                         1 + static_cast<float>(dice.Below(120)) / 0.9f);
    const gfx::Rect pixels = InPicture(box, zoom, source, area.size());
    EXPECT_TRUE(gfx::Rect(area.size()).Contains(pixels) || pixels.IsEmpty()) << seed;
    gfx::RectF shown = gfx::ScaleRect(box, zoom * scale);
    shown.Offset(-area.OffsetFromOrigin());
    shown.Intersect(gfx::RectF(gfx::SizeF(area.size())));
    if (shown.IsEmpty()) {
      continue;
    }
    ++checked;
    const gfx::Rect must = gfx::ToEnclosingRect(shown);
    EXPECT_TRUE(pixels.Contains(must))
        << seed << " scale " << scale << " zoom " << zoom << " source " << source.ToString()
        << " box " << box.ToString() << " hatched " << pixels.ToString() << " shown "
        << must.ToString();
  }
  EXPECT_GT(checked, 1500u);
}

TEST(WithheldFieldsTest, EveryPixelOfEveryHatchedBoxIsGreyAndNoOtherChanges) {
  for (uint64_t seed = 0; seed < 300; ++seed) {
    Dice dice(seed);
    SkBitmap picture;
    picture.allocN32Pixels(20 + static_cast<int>(dice.Below(60)),
                           20 + static_cast<int>(dice.Below(60)));
    picture.eraseColor(SK_ColorWHITE);
    std::vector<gfx::Rect> boxes;
    for (size_t count = dice.Below(4); count > 0; --count) {
      boxes.emplace_back(static_cast<int>(dice.Below(100)) - 20,
                         static_cast<int>(dice.Below(100)) - 20, static_cast<int>(dice.Below(40)),
                         static_cast<int>(dice.Below(40)));
      picture.erase(SK_ColorRED, SkIRect::MakeXYWH(boxes.back().x(), boxes.back().y(),
                                                   boxes.back().width(), boxes.back().height()));
    }
    const float scale = 1 + static_cast<float>(dice.Below(3)) / 2;
    Hatch(picture, boxes, scale);
    for (int y = 0; y < picture.height(); ++y) {
      for (int x = 0; x < picture.width(); ++x) {
        const SkColor color = picture.getColor(x, y);
        const bool hatched =
            std::ranges::any_of(boxes, [&](const gfx::Rect& box) { return box.Contains(x, y); });
        if (hatched) {
          ASSERT_EQ(SkColorGetR(color), SkColorGetG(color)) << seed << " " << x << "," << y;
          ASSERT_EQ(SkColorGetG(color), SkColorGetB(color)) << seed << " " << x << "," << y;
        } else {
          ASSERT_EQ(color, SK_ColorWHITE) << seed << " " << x << "," << y;
        }
      }
    }
  }
}

}
}
