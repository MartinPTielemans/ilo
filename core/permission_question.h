#ifndef BROWSER_CORE_PERMISSION_QUESTION_H_
#define BROWSER_CORE_PERMISSION_QUESTION_H_

#include <memory>
#include <optional>
#include <vector>

#include "base/memory/weak_ptr.h"
#include "browser_core/public/browser_core.h"
#include "components/permissions/permission_prompt.h"

namespace browser_core {

class PermissionQuestion : public permissions::PermissionPrompt {
 public:
  static std::unique_ptr<permissions::PermissionPrompt> Create(
      content::WebContents* contents,
      permissions::PermissionPrompt::Delegate* delegate);
  static void Answer(bc_id tab, int answer);
  static bool Quiet(bc_id tab);
  static bool Pending(content::WebContents* contents);

  PermissionQuestion(const PermissionQuestion&) = delete;
  PermissionQuestion& operator=(const PermissionQuestion&) = delete;
  ~PermissionQuestion() override;

  bool UpdateAnchor() override;
  TabSwitchingBehavior GetTabSwitchingBehavior() override;
  permissions::PermissionPromptDisposition GetPromptDisposition() const override;
  bool IsAskPrompt() const override;
  std::optional<gfx::Rect> GetViewBoundsInScreen() const override;
  std::vector<permissions::ElementAnchoredBubbleVariant> GetPromptVariants() const override;
  std::optional<permissions::feature_params::PermissionElementPromptPosition> GetPromptPosition()
      const override;

 private:
  PermissionQuestion(bc_id tab, permissions::PermissionPrompt::Delegate* delegate);

  static void Changed(bc_id tab);
  static void Report(bc_id tab);

  const bc_id tab_;
  const base::WeakPtr<permissions::PermissionPrompt::Delegate> delegate_;
};

}

#endif
