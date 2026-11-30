#ifndef BROWSER_CORE_PLATFORM_LINUX_UI_TEXT_INPUT_H_
#define BROWSER_CORE_PLATFORM_LINUX_UI_TEXT_INPUT_H_

#include <optional>
#include <string>
#include <vector>

#include "base/memory/raw_ptr.h"
#include "base/memory/weak_ptr.h"
#include "ui/aura/window_tracker.h"
#include "ui/base/ime/text_input_client.h"
#include "ui/gfx/geometry/rect.h"

namespace views {
class Widget;
}

namespace browser_core::platform {

class UITextInput : public ui::TextInputClient {
 public:
  explicit UITextInput(views::Widget* widget, bool app_window = false);
  UITextInput(const UITextInput&) = delete;
  UITextInput& operator=(const UITextInput&) = delete;
  ~UITextInput() override;

  void SetCaret(std::optional<gfx::Rect> caret);
  void SetKeyboard(bool ui);
  void HoldForPage(bool hold, bool claimed);
  bool attached() const { return attached_; }

  base::WeakPtr<ui::TextInputClient> AsWeakPtr() override;
  void SetCompositionText(const ui::CompositionText& composition) override;
  size_t ConfirmCompositionText(bool keep_selection) override;
  void ClearCompositionText() override;
  void InsertText(const std::u16string& text, InsertTextCursorBehavior cursor_behavior) override;
  void InsertChar(const ui::KeyEvent& event) override;
  ui::TextInputType GetTextInputType() const override;
  ui::TextInputMode GetTextInputMode() const override;
  base::i18n::TextDirection GetTextDirection() const override;
  int GetTextInputFlags() const override;
  bool CanComposeInline() const override;
  gfx::Rect GetCaretBounds() const override;
  gfx::Rect GetSelectionBoundingBox() const override;
  bool GetCompositionCharacterBounds(size_t index, gfx::Rect* rect) const override;
  bool HasCompositionText() const override;
  FocusReason GetFocusReason() const override;
  bool GetTextRange(gfx::Range* range) const override;
  bool GetCompositionTextRange(gfx::Range* range) const override;
  bool GetEditableSelectionRange(gfx::Range* range) const override;
  bool SetEditableSelectionRange(const gfx::Range& range) override;
  bool GetTextFromRange(const gfx::Range& range, std::u16string* text) const override;
  void OnInputMethodChanged() override;
  bool ChangeTextDirectionAndLayoutAlignment(base::i18n::TextDirection direction) override;
  void ExtendSelectionAndDelete(size_t before, size_t after) override;
  void EnsureCaretNotInRect(const gfx::Rect& rect) override;
  bool IsTextEditCommandEnabled(ui::TextEditCommand command) const override;
  void SetTextEditCommandForNextKeyEvent(ui::TextEditCommand command) override;
  ukm::SourceId GetClientSourceForMetrics() const override;
  bool ShouldDoLearning() override;
  void GetActiveTextInputControlLayoutBounds(std::optional<gfx::Rect>* control_bounds,
                                             std::optional<gfx::Rect>* selection_bounds) override;
  bool SetCompositionFromExistingText(const gfx::Range& range,
                                      const std::vector<ui::ImeTextSpan>& spans) override;

 private:
  void Update();
  void Attach();
  void Detach();
  void Composed(const std::u16string& text);
  void Committed(const std::u16string& text);
  bool ToField() const { return caret_.has_value() && keyboard_; }
  void GiveKept();
  void EndHold();

  enum class Hold {
    kNone,
    kAnswer,
    kCaret,
  };

  raw_ptr<views::Widget> widget_;
  const bool app_window_;
  std::optional<gfx::Rect> caret_;
  bool keyboard_ = false;
  bool attached_ = false;
  Hold hold_ = Hold::kNone;
  std::u16string composition_;
  std::u16string kept_;
  bool composition_kept_ = false;
  base::WeakPtr<ui::TextInputClient> page_;
  aura::WindowTracker page_window_;
  base::WeakPtrFactory<UITextInput> weak_factory_{this};
};

}

#endif
