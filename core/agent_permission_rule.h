#ifndef BROWSER_CORE_AGENT_PERMISSION_RULE_H_
#define BROWSER_CORE_AGENT_PERMISSION_RULE_H_

#include <bitset>
#include <cstddef>
#include <string_view>

#include "browser_core/agent_space_rule.h"

namespace browser_core::agent_permission_rule {

enum class Kind {
  kCamera,
  kCameraPanTiltZoom,
  kMicrophone,
  kLocation,
  kClipboardRead,
  kClipboardWrite,
  kScreenCapture,
  kNotifications,
  kFilePicker,
  kMidi,
  kLocalFonts,
  kWindowManagement,
  kIdleDetection,
  kSensors,
  kLocalNetwork,
  kCapturedSurfaceControl,
  kSpeakerSelection,
  kKeyboardLock,
  kPointerLock,
  kAutomaticFullscreen,
  kVr,
  kAr,
  kHandTracking,
  kWebAppInstallation,
  kNfc,
  kSmartCard,
  kWebPrinting,
  kFileHandle,
  kColorPicker,
  kPrint,
  kClientCertificate,
  kCast,
  kExtensionInstall,
  kFederatedSignIn,
  kShare,
  kAppInstall,
  kDigitalIdentity,
  kOther,
  kLeftAsToday,
};
inline constexpr size_t kKinds = static_cast<size_t>(Kind::kLeftAsToday) + 1;

bool Refuses(Kind kind, const agent_space_rule::Tab& tab);

struct Handed {
  bool handed = false;
  bool on_given_origin = false;
  bool users_press = false;
  bool camera = false;
  bool microphone = false;
  bool call_document = false;
};

bool RefusesAsk(Kind kind, const agent_space_rule::Tab& tab, const Handed& handed);

bool RefusesStatus(Kind kind, const agent_space_rule::Tab& tab, const Handed& handed);

inline constexpr char kEntryAction[] = "request_permission ";
inline constexpr char kEntryReason[] = "agent_space";
const char* CodeWord(Kind kind);

inline constexpr char kEntryReasonUsersHold[] = "agent_space_users_hold";

const char* EntryReason(bool cancelled_question,
                        Kind kind,
                        const agent_space_rule::Tab& tab,
                        const Handed& handed);

bool RefusesFileHandle(bool site_storage, const agent_space_rule::Tab& tab);

bool RefusesClientCertificate(bool any_to_offer, const agent_space_rule::Tab& tab);

class EntriesMade {
 public:
  bool First(Kind kind, std::string_view reason = kEntryReason);

 private:
  std::bitset<kKinds> made_;
  std::bitset<kKinds> users_hold_made_;
};

enum class Taken {
  kNo,
  kCancelled,
  kDropped,
};

Taken TakesRequest(bool link_handler_offer, const agent_space_rule::Tab& tab);

enum class PagePopup {
  kSystemMenu,
  kWindow,
};

// |users_press| says the page's last press is the user's (protected_move_rule.h), so the user,
// not an agent or the page alone, opens it.
bool RefusesPagePopup(PagePopup popup, const agent_space_rule::Tab& tab, bool users_press);

enum class ShutField {
  kNone,
  kSelect,
  kDateOrTime,
  kColor,
};

struct Markup {
  std::string_view tag;
  std::string_view type;
  bool multiple = false;
  std::string_view size;
};

ShutField ShutFieldClicked(const Markup& element, const agent_space_rule::Tab& tab);

std::string_view ShutWord(ShutField field);

enum class DownloadQuestion {
  kUsersSaveAs,
  kUsersSetting,
  kPlaceUnusable,
};

enum class DownloadAnswer {
  kLeft,
  kGoesOn,
  kCancelled,
};

DownloadAnswer AnswersDownloadQuestion(DownloadQuestion question, const agent_space_rule::Tab& tab);

}

#endif
