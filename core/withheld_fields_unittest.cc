#include "browser_core/withheld_fields.h"

#include <optional>
#include <string>
#include <vector>

#include "base/values.h"
#include "testing/gtest/include/gtest/gtest.h"
#include "third_party/skia/include/core/SkBitmap.h"
#include "third_party/skia/include/core/SkColor.h"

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
            gfx::Rect(10, 580, 100, 20));
  EXPECT_EQ(InPicture(gfx::RectF(10, -20, 100, 40), 1, view, picture), gfx::Rect(10, 0, 100, 20));
  EXPECT_EQ(InPicture(gfx::RectF(10, 20, 100, 40), 1, view, gfx::Size(1600, 1200)),
            gfx::Rect(20, 40, 200, 80));
  EXPECT_EQ(InPicture(gfx::RectF(10.5f, 20, 100, 40.2f), 1.25f, view, gfx::Size(1600, 1200)),
            gfx::Rect(26, 50, 251, 101));
  const gfx::Rect area(100, 200, 200, 100);
  EXPECT_EQ(InPicture(gfx::RectF(110, 220, 50, 30), 1, area, gfx::Size(400, 200)),
            gfx::Rect(20, 40, 100, 60));
  EXPECT_EQ(InPicture(gfx::RectF(250, 280, 100, 40), 1, area, gfx::Size(400, 200)),
            gfx::Rect(300, 160, 100, 40));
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

}
}
