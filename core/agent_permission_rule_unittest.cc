#include "browser_core/agent_permission_rule.h"

#include <cstdint>
#include <set>
#include <string>
#include <string_view>
#include <utility>

#include "testing/gtest/include/gtest/gtest.h"

namespace browser_core::agent_permission_rule {
namespace {

using agent_space_rule::Tab;

constexpr Tab kUsers{};
constexpr Tab kAgents{.agents = true};
constexpr Tab kHeld{.agents = true, .held = true};

Kind KindAt(size_t at) {
  return static_cast<Kind>(at);
}

TEST(AgentPermissionRule, AUsersTabIsRefusedNothing) {
  for (size_t at = 0; at < kKinds; ++at) {
    EXPECT_FALSE(Refuses(KindAt(at), kUsers)) << at;
  }
}

TEST(AgentPermissionRule, AnAgentsSpaceIsRefusedEveryKindButThoseLeftAsToday) {
  for (size_t at = 0; at < kKinds; ++at) {
    EXPECT_EQ(Refuses(KindAt(at), kAgents), KindAt(at) != Kind::kLeftAsToday) << at;
  }
}

TEST(AgentPermissionRule, AHeldTabIsRefusedAsOneNotHeldButForWhatTheUserDoesThemselves) {
  for (size_t at = 0; at < kKinds; ++at) {
    const Kind kind = KindAt(at);
    if (kind == Kind::kClipboardWrite || kind == Kind::kPrint || kind == Kind::kClientCertificate ||
        kind == Kind::kCast || kind == Kind::kExtensionInstall || kind == Kind::kFederatedSignIn ||
        kind == Kind::kShare || kind == Kind::kAppInstall || kind == Kind::kDigitalIdentity) {
      EXPECT_FALSE(Refuses(kind, kHeld));
      continue;
    }
    EXPECT_EQ(Refuses(kind, kHeld), Refuses(kind, kAgents)) << at;
  }
}

template <typename Each>
void ForEveryState(Each each) {
  for (const Tab& tab : {kUsers, kAgents, kHeld}) {
    for (int bits = 0; bits < 64; ++bits) {
      each(tab, Handed{.handed = (bits & 1) != 0,
                       .on_given_origin = (bits & 2) != 0,
                       .users_press = (bits & 4) != 0,
                       .camera = (bits & 8) != 0,
                       .microphone = (bits & 16) != 0,
                       .call_document = (bits & 32) != 0});
    }
  }
}

constexpr Handed kTakenOver{.handed = true, .on_given_origin = true, .users_press = true};

bool IsTheUsersOwnCall(Kind kind, const Tab& tab, const Handed& handed) {
  return (kind == Kind::kCamera || kind == Kind::kMicrophone) && tab.agents && tab.held &&
         handed.handed && handed.on_given_origin && handed.users_press;
}

TEST(AgentPermissionRule, AHandedTabTheUserTookOverAnswersItsCameraAndMicrophoneAsSaved) {
  EXPECT_FALSE(RefusesAsk(Kind::kCamera, kHeld, kTakenOver));
  EXPECT_FALSE(RefusesAsk(Kind::kMicrophone, kHeld, kTakenOver));
}

TEST(AgentPermissionRule, AnAskIsRefusedAsEverInEveryStateButThatOne) {
  ForEveryState([](const Tab& tab, const Handed& handed) {
    for (size_t at = 0; at < kKinds; ++at) {
      const Kind kind = KindAt(at);
      if (IsTheUsersOwnCall(kind, tab, handed)) {
        EXPECT_FALSE(RefusesAsk(kind, tab, handed)) << at;
        continue;
      }
      EXPECT_EQ(RefusesAsk(kind, tab, handed), Refuses(kind, tab))
          << at << " " << tab.agents << tab.held << handed.handed << handed.on_given_origin
          << handed.users_press;
    }
  });
}

TEST(AgentPermissionRule, AHandedTabTheAgentDrivesIsRefusedTheCameraAndTheMicrophone) {
  const Handed driven{.handed = true, .on_given_origin = true};
  EXPECT_TRUE(RefusesAsk(Kind::kCamera, kAgents, driven));
  EXPECT_TRUE(RefusesAsk(Kind::kMicrophone, kAgents, driven));
}

TEST(AgentPermissionRule, AHandedTabHeldAtAHandoffIsRefusedTheCameraAndTheMicrophone) {
  const Handed handed_off{.handed = true, .on_given_origin = true};
  EXPECT_TRUE(RefusesAsk(Kind::kCamera, kHeld, handed_off));
  EXPECT_TRUE(RefusesAsk(Kind::kMicrophone, kHeld, handed_off));
}

TEST(AgentPermissionRule, AHandedTabHeldForAPasskeyIsRefusedTheCameraAndTheMicrophone) {
  const Handed for_a_passkey{.handed = true, .on_given_origin = true, .users_press = false};
  EXPECT_TRUE(RefusesAsk(Kind::kCamera, kHeld, for_a_passkey));
  EXPECT_TRUE(RefusesAsk(Kind::kMicrophone, kHeld, for_a_passkey));
  EXPECT_STREQ(EntryReason(true, Kind::kCamera, kHeld, for_a_passkey),
               kEntryReason);
}

TEST(AgentPermissionRule, AHandedTabOffTheOriginItWasGivenOnIsRefusedThemTakenOverOrNot) {
  const Handed elsewhere{.handed = true, .users_press = true};
  EXPECT_TRUE(RefusesAsk(Kind::kCamera, kHeld, elsewhere));
  EXPECT_TRUE(RefusesAsk(Kind::kMicrophone, kHeld, elsewhere));
}

TEST(AgentPermissionRule, APageTheAgentOpenedIsRefusedThemTakenOverOrNot) {
  const Handed opened{.on_given_origin = true, .users_press = true};
  EXPECT_TRUE(RefusesAsk(Kind::kCamera, kHeld, opened));
  EXPECT_TRUE(RefusesAsk(Kind::kMicrophone, kHeld, opened));
  EXPECT_TRUE(RefusesAsk(Kind::kCamera, kHeld, {}));
  EXPECT_TRUE(RefusesAsk(Kind::kMicrophone, kHeld, {}));
}

TEST(AgentPermissionRule, NoOtherKindIsAnsweredAsSavedInATabTheUserTookOver) {
  for (size_t at = 0; at < kKinds; ++at) {
    const Kind kind = KindAt(at);
    if (kind == Kind::kCamera || kind == Kind::kMicrophone) {
      continue;
    }
    EXPECT_EQ(RefusesAsk(kind, kHeld, kTakenOver), Refuses(kind, kHeld)) << at;
  }
  EXPECT_TRUE(RefusesAsk(Kind::kCameraPanTiltZoom, kHeld, kTakenOver));
  EXPECT_TRUE(RefusesAsk(Kind::kScreenCapture, kHeld, kTakenOver));
}

constexpr Handed kInACall{.handed = true,
                          .on_given_origin = true,
                          .camera = true,
                          .microphone = true,
                          .call_document = true};

bool IsTheCallHandedOver(Kind kind, const Tab& tab, const Handed& handed) {
  return tab.agents && handed.handed && handed.on_given_origin && handed.call_document &&
         ((kind == Kind::kCamera && handed.camera) ||
          (kind == Kind::kMicrophone && handed.microphone));
}

TEST(AgentPermissionRule, ACallHandedOverHasItsCameraAndMicrophoneReadAsSaved) {
  for (const Tab& tab : {kAgents, kHeld}) {
    EXPECT_FALSE(RefusesStatus(Kind::kCamera, tab, kInACall));
    EXPECT_FALSE(RefusesStatus(Kind::kMicrophone, tab, kInACall));
  }
}

TEST(AgentPermissionRule, ADeviceTheCallDidntUseReadsAsRefused) {
  Handed camera_only = kInACall;
  camera_only.microphone = false;
  EXPECT_FALSE(RefusesStatus(Kind::kCamera, kAgents, camera_only));
  EXPECT_TRUE(RefusesStatus(Kind::kMicrophone, kAgents, camera_only));
  Handed microphone_only = kInACall;
  microphone_only.camera = false;
  EXPECT_TRUE(RefusesStatus(Kind::kCamera, kAgents, microphone_only));
  EXPECT_FALSE(RefusesStatus(Kind::kMicrophone, kAgents, microphone_only));
}

TEST(AgentPermissionRule, ACallReadsAsRefusedOffTheOriginItWasGivenOn) {
  Handed elsewhere = kInACall;
  elsewhere.on_given_origin = false;
  EXPECT_TRUE(RefusesStatus(Kind::kCamera, kAgents, elsewhere));
  EXPECT_TRUE(RefusesStatus(Kind::kMicrophone, kHeld, elsewhere));
}

TEST(AgentPermissionRule, ANewDocumentHasNoCallThatCameWithTheTab) {
  Handed reloaded = kInACall;
  reloaded.call_document = false;
  for (const Tab& tab : {kAgents, kHeld}) {
    EXPECT_TRUE(RefusesStatus(Kind::kCamera, tab, reloaded));
    EXPECT_TRUE(RefusesStatus(Kind::kMicrophone, tab, reloaded));
  }
}

TEST(AgentPermissionRule, APageTheAgentOpenedReadsAsRefused) {
  Handed opened = kInACall;
  opened.handed = false;
  EXPECT_TRUE(RefusesStatus(Kind::kCamera, kAgents, opened));
  EXPECT_TRUE(RefusesStatus(Kind::kMicrophone, kHeld, opened));
}

TEST(AgentPermissionRule, TheStatusReadsAsRefusedAsEverInEveryOtherState) {
  ForEveryState([](const Tab& tab, const Handed& handed) {
    for (size_t at = 0; at < kKinds; ++at) {
      const Kind kind = KindAt(at);
      if (IsTheUsersOwnCall(kind, tab, handed) || IsTheCallHandedOver(kind, tab, handed)) {
        EXPECT_FALSE(RefusesStatus(kind, tab, handed)) << at;
        continue;
      }
      EXPECT_EQ(RefusesStatus(kind, tab, handed), Refuses(kind, tab))
          << at << " " << tab.agents << tab.held << handed.handed << handed.on_given_origin
          << handed.users_press << handed.camera << handed.microphone << handed.call_document;
    }
  });
}

TEST(AgentPermissionRule, ACallHandedOverOpensNoAsk) {
  ForEveryState([](const Tab& tab, const Handed& handed) {
    Handed without = handed;
    without.camera = false;
    without.microphone = false;
    without.call_document = false;
    for (size_t at = 0; at < kKinds; ++at) {
      EXPECT_EQ(RefusesAsk(KindAt(at), tab, handed), RefusesAsk(KindAt(at), tab, without)) << at;
    }
  });
  EXPECT_TRUE(RefusesAsk(Kind::kCamera, kAgents, kInACall));
  EXPECT_TRUE(RefusesAsk(Kind::kMicrophone, kAgents, kInACall));
}

TEST(AgentPermissionRule, TheKindsTheAppHasASentenceForKeepTheirWords) {
  EXPECT_STREQ(CodeWord(Kind::kCamera), "camera");
  EXPECT_STREQ(CodeWord(Kind::kCameraPanTiltZoom), "camera_pan_tilt_zoom");
  EXPECT_STREQ(CodeWord(Kind::kMicrophone), "microphone");
  EXPECT_STREQ(CodeWord(Kind::kLocation), "location");
  EXPECT_STREQ(CodeWord(Kind::kClipboardRead), "clipboard_read");
  EXPECT_STREQ(CodeWord(Kind::kClipboardWrite), "clipboard_write");
  EXPECT_STREQ(CodeWord(Kind::kScreenCapture), "screen_capture");
  EXPECT_STREQ(CodeWord(Kind::kNotifications), "notifications");
  EXPECT_STREQ(CodeWord(Kind::kFilePicker), "file_picker");
  EXPECT_STREQ(kEntryAction, "request_permission ");
  EXPECT_STREQ(kEntryReason, "agent_space");
}

TEST(AgentPermissionRule, EveryRefusedKindHasACodeWordOfItsOwn) {
  std::set<std::string> words;
  for (size_t at = 0; at < kKinds; ++at) {
    if (KindAt(at) == Kind::kLeftAsToday) {
      continue;
    }
    const std::string word = CodeWord(KindAt(at));
    ASSERT_FALSE(word.empty()) << at;
    for (char letter : word) {
      EXPECT_TRUE((letter >= 'a' && letter <= 'z') || letter == '_') << word;
    }
    EXPECT_TRUE(words.insert(word).second) << word;
  }
}

TEST(AgentPermissionRule, ADocumentHasOneEntryPerKind) {
  EntriesMade made;
  EXPECT_TRUE(made.First(Kind::kCamera));
  EXPECT_FALSE(made.First(Kind::kCamera));
  EXPECT_TRUE(made.First(Kind::kMicrophone));
  EXPECT_FALSE(made.First(Kind::kCamera));
  EXPECT_FALSE(made.First(Kind::kMicrophone));
  EntriesMade next;
  EXPECT_TRUE(next.First(Kind::kCamera));
}

TEST(AgentPermissionRule, AnEntryForAQuestionCancelledInTheUsersHoldCountsApart) {
  EntriesMade made;
  EXPECT_TRUE(made.First(Kind::kCamera));
  EXPECT_TRUE(made.First(Kind::kCamera, kEntryReasonUsersHold));
  EXPECT_FALSE(made.First(Kind::kCamera, kEntryReasonUsersHold));
  EXPECT_FALSE(made.First(Kind::kCamera));
  EXPECT_FALSE(made.First(Kind::kCamera, kEntryReason));
  EXPECT_TRUE(made.First(Kind::kMicrophone, kEntryReasonUsersHold));
  EXPECT_TRUE(made.First(Kind::kMicrophone));
}

TEST(AgentPermissionRule, AQuestionCancelledInAHandedTabTheUserTookOverHasAReasonOfItsOwn) {
  EXPECT_STREQ(EntryReason(true, Kind::kCamera, kHeld, kTakenOver),
               kEntryReasonUsersHold);
  EXPECT_STREQ(EntryReason(true, Kind::kMicrophone, kHeld, kTakenOver),
               kEntryReasonUsersHold);
  EXPECT_STREQ(kEntryReasonUsersHold, "agent_space_users_hold");
}

TEST(AgentPermissionRule, EveryOtherEntryHasTheOneReason) {
  ForEveryState([](const Tab& tab, const Handed& handed) {
    for (size_t at = 0; at < kKinds; ++at) {
      const Kind kind = KindAt(at);
      EXPECT_STREQ(EntryReason(false, kind, tab, handed), kEntryReason);
      EXPECT_STREQ(EntryReason(true, kind, tab, handed),
                   IsTheUsersOwnCall(kind, tab, handed) ? kEntryReasonUsersHold : kEntryReason)
          << at << " " << tab.agents << tab.held << handed.handed << handed.on_given_origin
          << handed.users_press;
    }
  });
  EXPECT_STREQ(EntryReason(true, Kind::kCameraPanTiltZoom, kHeld,
                           kTakenOver),
               kEntryReason);
  EXPECT_STREQ(EntryReason(true, Kind::kOther, kHeld, kTakenOver),
               kEntryReason);
  const Handed handed_off{.handed = true, .on_given_origin = true};
  EXPECT_STREQ(EntryReason(true, Kind::kCamera, kHeld, handed_off),
               kEntryReason);
}

TEST(AgentPermissionRule, AUsersTabKeepsItsHandlesOnFiles) {
  EXPECT_FALSE(RefusesFileHandle(false, kUsers));
  EXPECT_FALSE(RefusesFileHandle(true, kUsers));
}

TEST(AgentPermissionRule, AHandleOnAUsersFileIsRefusedInAnAgentsSpace) {
  EXPECT_TRUE(RefusesFileHandle(false, kAgents));
}

TEST(AgentPermissionRule, AHeldTabIsRefusedAHandleOnAUsersFileToo) {
  EXPECT_TRUE(RefusesFileHandle(false, kHeld));
}

TEST(AgentPermissionRule, ASitesOwnStorageIsItsPagesInAnyTab) {
  EXPECT_FALSE(RefusesFileHandle(true, kAgents));
  EXPECT_FALSE(RefusesFileHandle(true, kHeld));
}

TEST(AgentPermissionRule, AFrameInNoTabKeepsItsHandles) {
  EXPECT_FALSE(RefusesFileHandle(false, Tab{}));
}

TEST(AgentPermissionRule, AUsersTabHasTheColorPicker) {
  EXPECT_FALSE(Refuses(Kind::kColorPicker, kUsers));
}

TEST(AgentPermissionRule, APageInAnAgentsSpaceHasNoColorPicker) {
  EXPECT_TRUE(Refuses(Kind::kColorPicker, kAgents));
}

TEST(AgentPermissionRule, AHeldTabHasNoColorPickerEither) {
  EXPECT_TRUE(Refuses(Kind::kColorPicker, kHeld));
}

TEST(AgentPermissionRule, AUsersTabPrints) {
  EXPECT_FALSE(Refuses(Kind::kPrint, kUsers));
}

TEST(AgentPermissionRule, APageInAnAgentsSpaceIsRefusedAPrint) {
  EXPECT_TRUE(Refuses(Kind::kPrint, kAgents));
}

TEST(AgentPermissionRule, AHeldTabPrints) {
  EXPECT_FALSE(Refuses(Kind::kPrint, kHeld));
}

TEST(AgentPermissionRule, AUsersTabIsShownTheDevicesToCastTo) {
  EXPECT_FALSE(Refuses(Kind::kCast, kUsers));
}

TEST(AgentPermissionRule, APageInAnAgentsSpaceIsShownNoDevicesToCastTo) {
  EXPECT_TRUE(Refuses(Kind::kCast, kAgents));
  EXPECT_STREQ(CodeWord(Kind::kCast), "cast");
}

TEST(AgentPermissionRule, AHeldTabIsShownTheDevicesToCastTo) {
  EXPECT_FALSE(Refuses(Kind::kCast, kHeld));
}

TEST(AgentPermissionRule, AUsersTabAsksWhetherToAddAnExtension) {
  EXPECT_FALSE(Refuses(Kind::kExtensionInstall, kUsers));
}

TEST(AgentPermissionRule, APageInAnAgentsSpaceAsksNothingOfAnExtensionsInstall) {
  EXPECT_TRUE(Refuses(Kind::kExtensionInstall, kAgents));
  EXPECT_STREQ(CodeWord(Kind::kExtensionInstall), "extension_install");
}

TEST(AgentPermissionRule, AHeldTabAsksWhetherToAddAnExtension) {
  EXPECT_FALSE(Refuses(Kind::kExtensionInstall, kHeld));
}

TEST(AgentPermissionRule, AUsersTabIsOfferedTheUsersAccountsToSignInWith) {
  EXPECT_FALSE(Refuses(Kind::kFederatedSignIn, kUsers));
}

TEST(AgentPermissionRule, APageInAnAgentsSpaceIsOfferedNoAccountToSignInWith) {
  EXPECT_TRUE(Refuses(Kind::kFederatedSignIn, kAgents));
  EXPECT_STREQ(CodeWord(Kind::kFederatedSignIn), "federated_sign_in");
}

TEST(AgentPermissionRule, AHeldTabIsOfferedTheUsersAccountsToSignInWith) {
  EXPECT_FALSE(Refuses(Kind::kFederatedSignIn, kHeld));
}

TEST(AgentPermissionRule, AUsersTabShares) {
  EXPECT_FALSE(Refuses(Kind::kShare, kUsers));
}

TEST(AgentPermissionRule, APageInAnAgentsSpaceIsShownNoSheetToShareWith) {
  EXPECT_TRUE(Refuses(Kind::kShare, kAgents));
  EXPECT_STREQ(CodeWord(Kind::kShare), "share");
}

TEST(AgentPermissionRule, AHeldTabShares) {
  EXPECT_FALSE(Refuses(Kind::kShare, kHeld));
}

TEST(AgentPermissionRule, AUsersTabIsAskedWhetherToInstallAnApp) {
  EXPECT_FALSE(Refuses(Kind::kAppInstall, kUsers));
}

TEST(AgentPermissionRule, APageInAnAgentsSpaceIsShownNoDialogToInstallAnApp) {
  EXPECT_TRUE(Refuses(Kind::kAppInstall, kAgents));
  EXPECT_STREQ(CodeWord(Kind::kAppInstall), "app_install");
}

TEST(AgentPermissionRule, AHeldTabIsAskedWhetherToInstallAnApp) {
  EXPECT_FALSE(Refuses(Kind::kAppInstall, kHeld));
}

TEST(AgentPermissionRule, AUsersTabIsAskedForADigitalId) {
  EXPECT_FALSE(Refuses(Kind::kDigitalIdentity, kUsers));
}

TEST(AgentPermissionRule, APageInAnAgentsSpaceIsShownNoDialogForADigitalId) {
  EXPECT_TRUE(Refuses(Kind::kDigitalIdentity, kAgents));
  EXPECT_STREQ(CodeWord(Kind::kDigitalIdentity), "digital_identity");
}

TEST(AgentPermissionRule, AHeldTabIsAskedForADigitalId) {
  EXPECT_FALSE(Refuses(Kind::kDigitalIdentity, kHeld));
}

TEST(AgentPermissionRule, AUsersTabIsShownTheCertificateChooser) {
  EXPECT_FALSE(RefusesClientCertificate(true, kUsers));
}

TEST(AgentPermissionRule, ALoadInAnAgentsSpaceThatAsksACertificateIsEnded) {
  EXPECT_TRUE(RefusesClientCertificate(true, kAgents));
}

TEST(AgentPermissionRule, AHeldTabIsShownTheCertificateChooser) {
  EXPECT_FALSE(RefusesClientCertificate(true, kHeld));
}

TEST(AgentPermissionRule, ALoadWithNoCertificateToOfferGoesOnInAnyTab) {
  EXPECT_FALSE(RefusesClientCertificate(false, kUsers));
  EXPECT_FALSE(RefusesClientCertificate(false, kAgents));
  EXPECT_FALSE(RefusesClientCertificate(false, kHeld));
}

TEST(AgentPermissionRule, AUsersTabOpensASelectsSystemMenu) {
  EXPECT_FALSE(RefusesPagePopup(PagePopup::kSystemMenu, kUsers, false));
}

TEST(AgentPermissionRule, APageInAnAgentsSpaceOpensNoSystemMenu) {
  EXPECT_TRUE(RefusesPagePopup(PagePopup::kSystemMenu, kAgents, false));
}

TEST(AgentPermissionRule, AHeldTabOpensASelectsSystemMenu) {
  EXPECT_FALSE(RefusesPagePopup(PagePopup::kSystemMenu, kHeld, false));
}

TEST(AgentPermissionRule, AUsersTabOpensAPagesPopupWindow) {
  EXPECT_FALSE(RefusesPagePopup(PagePopup::kWindow, kUsers, false));
}

TEST(AgentPermissionRule, APageInAnAgentsSpaceOpensNoPopupWindow) {
  EXPECT_TRUE(RefusesPagePopup(PagePopup::kWindow, kAgents, false));
}

TEST(AgentPermissionRule, AHeldTabOpensAPagesPopupWindow) {
  EXPECT_FALSE(RefusesPagePopup(PagePopup::kWindow, kHeld, false));
}

TEST(AgentPermissionRule, TheUsersOwnPressInAnAgentsPageOpensItsPopups) {
  EXPECT_FALSE(RefusesPagePopup(PagePopup::kSystemMenu, kAgents, true));
  EXPECT_FALSE(RefusesPagePopup(PagePopup::kWindow, kAgents, true));
}

constexpr Markup kSelect{.tag = "SELECT"};
constexpr Markup kDate{.tag = "INPUT", .type = "date"};
constexpr Markup kColor{.tag = "INPUT", .type = "color"};

TEST(AgentPermissionRule, AnAgentsClickIsToldASelectStaysShut) {
  EXPECT_EQ(ShutFieldClicked(kSelect, kAgents), ShutField::kSelect);
  EXPECT_EQ(ShutFieldClicked({.tag = "SELECT", .size = "1"}, kAgents), ShutField::kSelect);
  EXPECT_EQ(ShutFieldClicked({.tag = "SELECT", .size = "none"}, kAgents), ShutField::kSelect);
}

TEST(AgentPermissionRule, AnAgentsClickIsToldADateOrTimeFieldOpensNoCalendar) {
  for (std::string_view type : {"date", "datetime-local", "month", "week", "time", "DATE"}) {
    EXPECT_EQ(ShutFieldClicked({.tag = "INPUT", .type = type}, kAgents), ShutField::kDateOrTime)
        << type;
  }
}

TEST(AgentPermissionRule, AnAgentsClickIsToldAColorFieldOpensNoPicker) {
  EXPECT_EQ(ShutFieldClicked(kColor, kAgents), ShutField::kColor);
  EXPECT_EQ(ShutFieldClicked({.tag = "INPUT", .type = "Color"}, kAgents), ShutField::kColor);
}

TEST(AgentPermissionRule, ASelectThatDrawsItsListInThePageGetsNoWord) {
  EXPECT_EQ(ShutFieldClicked({.tag = "SELECT", .multiple = true}, kAgents), ShutField::kNone);
  for (std::string_view size : {"2", "10", " +4", "02", "3 lines"}) {
    EXPECT_EQ(ShutFieldClicked({.tag = "SELECT", .size = size}, kAgents), ShutField::kNone) << size;
  }
  for (std::string_view size : {"", "0", "1", "01", "-3", "+1"}) {
    EXPECT_EQ(ShutFieldClicked({.tag = "SELECT", .size = size}, kAgents), ShutField::kSelect)
        << size;
  }
}

TEST(AgentPermissionRule, AnyOtherElementGetsNoWord) {
  for (std::string_view type : {"", "text", "datetime", "range", "file", "dates", "colour"}) {
    EXPECT_EQ(ShutFieldClicked({.tag = "INPUT", .type = type}, kAgents), ShutField::kNone) << type;
  }
  EXPECT_EQ(ShutFieldClicked({.tag = "DIV", .type = "date"}, kAgents), ShutField::kNone);
  EXPECT_EQ(ShutFieldClicked({.tag = "BUTTON", .type = "color"}, kAgents), ShutField::kNone);
  EXPECT_EQ(ShutFieldClicked({.tag = "select"}, kAgents), ShutField::kNone);
  EXPECT_EQ(ShutFieldClicked({.tag = ""}, kAgents), ShutField::kNone);
}

TEST(AgentPermissionRule, AHeldTabsClickGetsNoWord) {
  for (const Markup& element : {kSelect, kDate, kColor}) {
    EXPECT_EQ(ShutFieldClicked(element, kHeld), ShutField::kNone) << element.type;
  }
}

TEST(AgentPermissionRule, AClickInAUsersTabGetsNoWord) {
  for (const Markup& element : {kSelect, kDate, kColor}) {
    EXPECT_EQ(ShutFieldClicked(element, kUsers), ShutField::kNone) << element.type;
  }
}

TEST(AgentPermissionRule, EachShutFieldHasACodeWordOfItsOwn) {
  EXPECT_EQ(ShutWord(ShutField::kNone), "");
  EXPECT_EQ(ShutWord(ShutField::kSelect), "select");
  EXPECT_EQ(ShutWord(ShutField::kDateOrTime), "date_time");
  EXPECT_EQ(ShutWord(ShutField::kColor), "color");
}

constexpr DownloadQuestion kDownloadQuestions[] = {
    DownloadQuestion::kUsersSaveAs,
    DownloadQuestion::kUsersSetting,
    DownloadQuestion::kPlaceUnusable,
};

TEST(AgentPermissionRule, AUsersTabIsAskedWhereADownloadGoes) {
  for (DownloadQuestion question : kDownloadQuestions) {
    EXPECT_EQ(AnswersDownloadQuestion(question, kUsers), DownloadAnswer::kLeft);
  }
}

TEST(AgentPermissionRule, ADownloadInAnAgentsSpaceGoesOnWhereTheUsersSettingWouldAsk) {
  EXPECT_EQ(AnswersDownloadQuestion(DownloadQuestion::kUsersSetting, kAgents),
            DownloadAnswer::kGoesOn);
}

TEST(AgentPermissionRule, ADownloadInAnAgentsSpaceIsCancelledWhereItsPlaceCantTakeIt) {
  EXPECT_EQ(AnswersDownloadQuestion(DownloadQuestion::kPlaceUnusable, kAgents),
            DownloadAnswer::kCancelled);
}

TEST(AgentPermissionRule, TheUsersOwnSaveAsIsTheirsInAnAgentsSpace) {
  EXPECT_EQ(AnswersDownloadQuestion(DownloadQuestion::kUsersSaveAs, kAgents),
            DownloadAnswer::kLeft);
}

TEST(AgentPermissionRule, AHeldTabIsAskedWhereADownloadGoes) {
  for (DownloadQuestion question : kDownloadQuestions) {
    EXPECT_EQ(AnswersDownloadQuestion(question, kHeld), DownloadAnswer::kLeft);
  }
}

TEST(AgentPermissionRule, AUsersTabIsAskedAsEver) {
  EXPECT_EQ(TakesRequest(false, kUsers), Taken::kNo);
  EXPECT_EQ(TakesRequest(true, kUsers), Taken::kNo);
}

TEST(AgentPermissionRule, AQuestionForAPageInAnAgentsSpaceIsCancelled) {
  EXPECT_EQ(TakesRequest(false, kAgents), Taken::kCancelled);
}

TEST(AgentPermissionRule, ASitesOfferToHandleALinkIsDroppedUnanswered) {
  EXPECT_EQ(TakesRequest(true, kAgents), Taken::kDropped);
}

TEST(AgentPermissionRule, AHeldTabIsNotAskedEither) {
  EXPECT_EQ(TakesRequest(false, kHeld), Taken::kCancelled);
  EXPECT_EQ(TakesRequest(true, kHeld), Taken::kDropped);
}

TEST(AgentPermissionRule, NoStateOfATabAnAgentHasLetsAQuestionBeDrawn) {
  ForEveryState([](const Tab& tab, const Handed&) {
    for (bool offer : {false, true}) {
      EXPECT_EQ(TakesRequest(offer, tab) == Taken::kNo, !tab.agents) << tab.agents << tab.held;
    }
  });
  EXPECT_EQ(TakesRequest(false, kHeld), Taken::kCancelled);
}

constexpr agent_space_rule::Ask kAsks[] = {
    agent_space_rule::Ask::kPaste,          agent_space_rule::Ask::kCopy,
    agent_space_rule::Ask::kFilePicker,     agent_space_rule::Ask::kDevice,
    agent_space_rule::Ask::kLinkPreview,    agent_space_rule::Ask::kPictureInPicture,
    agent_space_rule::Ask::kAutoplay,
};

constexpr Markup kShutFields[] = {
    {.tag = "SELECT"},
    {.tag = "INPUT", .type = "date"},
    {.tag = "INPUT", .type = "Time"},
    {.tag = "INPUT", .type = "color"},
};

TEST(AgentPermissionRule, EveryAnswerInEveryStateOfATabKeepsTheAgentsSpaceShut) {
  size_t checked = 0;
  for (int tab_bits = 0; tab_bits < 4; ++tab_bits) {
    const Tab tab{.agents = (tab_bits & 1) != 0, .held = (tab_bits & 2) != 0};
    const Tab unheld{.agents = tab.agents};
    const bool shut = tab.agents && !tab.held;
    for (int bits = 0; bits < 64; ++bits) {
      const Handed handed{.handed = (bits & 1) != 0,
                          .on_given_origin = (bits & 2) != 0,
                          .users_press = (bits & 4) != 0,
                          .camera = (bits & 8) != 0,
                          .microphone = (bits & 16) != 0,
                          .call_document = (bits & 32) != 0};
      for (size_t at = 0; at < kKinds; ++at) {
        const Kind kind = KindAt(at);
        const bool call = kind == Kind::kCamera || kind == Kind::kMicrophone;
        const bool refused = Refuses(kind, tab);
        const bool ask = RefusesAsk(kind, tab, handed);
        const bool status = RefusesStatus(kind, tab, handed);
        const std::string state = std::to_string(at) + " " + std::to_string(tab_bits) + " " +
                                  std::to_string(bits);
        EXPECT_TRUE(!status || ask) << state;
        EXPECT_TRUE(!ask || refused) << state;
        EXPECT_TRUE(!refused || Refuses(kind, unheld)) << state;
        if (!tab.agents) {
          EXPECT_FALSE(refused || ask || status) << state;
        }
        if (shut) {
          EXPECT_EQ(ask, kind != Kind::kLeftAsToday) << state;
          EXPECT_EQ(status, kind != Kind::kLeftAsToday && !IsTheCallHandedOver(kind, tab, handed))
              << state;
        }
        if (!call) {
          EXPECT_EQ(ask, refused) << state;
          EXPECT_EQ(status, refused) << state;
        }
        for (bool cancelled : {false, true}) {
          const std::string_view reason = EntryReason(cancelled, kind, tab, handed);
          EXPECT_EQ(reason == kEntryReasonUsersHold,
                    cancelled && call && tab.agents && tab.held && handed.handed &&
                        handed.on_given_origin && handed.users_press)
              << state;
          EXPECT_TRUE(reason == kEntryReason || reason == kEntryReasonUsersHold) << state;
          ++checked;
        }
      }
    }
    for (agent_space_rule::Ask asked : kAsks) {
      const bool refused = agent_space_rule::Refuses(asked, tab);
      if (!tab.agents) {
        EXPECT_FALSE(refused) << tab_bits;
      }
      if (shut) {
        EXPECT_TRUE(refused) << tab_bits;
      }
    }
    for (agent_space_rule::Ask always : {agent_space_rule::Ask::kFilePicker,
                                         agent_space_rule::Ask::kDevice,
                                         agent_space_rule::Ask::kPictureInPicture}) {
      EXPECT_EQ(agent_space_rule::Refuses(always, tab), tab.agents) << tab_bits;
    }
    for (PagePopup popup : {PagePopup::kSystemMenu, PagePopup::kWindow}) {
      EXPECT_EQ(RefusesPagePopup(popup, tab, false), shut) << tab_bits;
      EXPECT_FALSE(RefusesPagePopup(popup, tab, true)) << tab_bits;
    }
    for (const Markup& field : kShutFields) {
      EXPECT_EQ(ShutFieldClicked(field, tab) != ShutField::kNone, shut) << tab_bits;
    }
    EXPECT_EQ(RefusesFileHandle(false, tab), tab.agents) << tab_bits;
    EXPECT_FALSE(RefusesFileHandle(true, tab)) << tab_bits;
    EXPECT_EQ(RefusesClientCertificate(true, tab), shut) << tab_bits;
    EXPECT_FALSE(RefusesClientCertificate(false, tab)) << tab_bits;
    for (DownloadQuestion question : kDownloadQuestions) {
      EXPECT_EQ(AnswersDownloadQuestion(question, tab) != DownloadAnswer::kLeft,
                shut && question != DownloadQuestion::kUsersSaveAs)
          << tab_bits;
    }
    for (bool offer : {false, true}) {
      EXPECT_EQ(TakesRequest(offer, tab) == Taken::kNo, !tab.agents) << tab_bits;
    }
  }
  EXPECT_EQ(checked, 4u * 64u * kKinds * 2u);
}

TEST(AgentPermissionRule, EveryPairOfEntriesIsFirstOnlyForItsOwnKindAndReason) {
  const std::string_view reasons[] = {kEntryReason, kEntryReasonUsersHold};
  size_t pairs = 0;
  for (size_t first = 0; first < kKinds * 2; ++first) {
    for (size_t second = 0; second < kKinds * 2; ++second) {
      EntriesMade made;
      EXPECT_TRUE(made.First(KindAt(first / 2), reasons[first % 2])) << first;
      EXPECT_EQ(made.First(KindAt(second / 2), reasons[second % 2]), first != second)
          << first << " " << second;
      EXPECT_FALSE(made.First(KindAt(second / 2), reasons[second % 2])) << first << " " << second;
      ++pairs;
    }
  }
  EXPECT_EQ(pairs, kKinds * kKinds * 4);
}

TEST(AgentPermissionRule, ALongRunOfEntriesIsFirstOncePerKindAndReason) {
  const std::string_view reasons[] = {kEntryReason, kEntryReasonUsersHold, "elsewhere"};
  uint64_t seed = 0x5eed;
  const auto next = [&seed] {
    uint64_t z = (seed += 0x9e3779b97f4a7c15u);
    z = (z ^ (z >> 30)) * 0xbf58476d1ce4e5b9u;
    z = (z ^ (z >> 27)) * 0x94d049bb133111ebu;
    return z ^ (z >> 31);
  };
  for (int run = 0; run < 64; ++run) {
    EntriesMade made;
    std::set<std::pair<size_t, bool>> seen;
    size_t firsts = 0;
    for (int call = 0; call < 512; ++call) {
      const size_t at = next() % kKinds;
      const std::string_view reason = reasons[next() % 3];
      const bool apart = reason == kEntryReasonUsersHold;
      const bool first = made.First(KindAt(at), reason);
      EXPECT_EQ(first, seen.insert({at, apart}).second) << run << " " << call;
      firsts += first;
    }
    EXPECT_EQ(firsts, seen.size()) << run;
    EXPECT_LE(firsts, kKinds * 2) << run;
  }
}

}
}
