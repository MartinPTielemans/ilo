#ifndef BROWSER_CORE_WEBRTC_H_
#define BROWSER_CORE_WEBRTC_H_

class Profile;

namespace browser_core {

void RegisterWebRtc();

void FollowProxy(Profile* profile);

void ApplyWebRtc();

}

#endif
