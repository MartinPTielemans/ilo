#ifndef BROWSER_CORE_SYNC_PAIRING_H_
#define BROWSER_CORE_SYNC_PAIRING_H_

#include <array>
#include <cstdint>
#include <optional>
#include <string>
#include <vector>

#include "base/functional/callback.h"
#include "base/time/time.h"
#include "base/timer/timer.h"
#include "browser_core/sync_words.h"

namespace browser_core {

using PairingKey = std::array<uint8_t, 32>;

struct PairingKeys {
  PairingKeys();
  explicit PairingKeys(const PairingKey& private_key);
  ~PairingKeys();

  PairingKey private_key;
  PairingKey public_key;
};

std::array<uint8_t, 32> PairingCommitment(const PairingKey& requester);

std::string PairingCode(const PairingKey& requester, const PairingKey& approver);

std::optional<std::vector<uint8_t>> SealPairing(const PairingKeys& approver,
                                                const PairingKey& requester,
                                                const std::string& pairing,
                                                const SyncSecret& secret);

std::optional<SyncSecret> OpenPairing(const PairingKeys& requester,
                                      const PairingKey& approver,
                                      const std::string& pairing,
                                      const std::vector<uint8_t>& sealed);

class PairingRequest {
 public:
  PairingRequest();
  explicit PairingRequest(const PairingKey& private_key);
  ~PairingRequest();

  const PairingKey& public_key() const { return keys_.public_key; }
  std::array<uint8_t, 32> commitment() const;

  bool Accept(const PairingKey& approver);
  const std::string& code() const { return code_; }

  std::optional<SyncSecret> Open(const std::string& pairing,
                                 const std::vector<uint8_t>& sealed) const;

 private:
  PairingKeys keys_;
  std::optional<PairingKey> approver_;
  std::string code_;
};

class PairingAnswer {
 public:
  explicit PairingAnswer(const std::array<uint8_t, 32>& commitment);
  PairingAnswer(const std::array<uint8_t, 32>& commitment, const PairingKey& private_key);
  ~PairingAnswer();

  const PairingKey& public_key() const { return keys_.public_key; }

  bool Reveal(const PairingKey& requester);
  const std::string& code() const { return code_; }

  std::optional<std::vector<uint8_t>> Seal(const std::string& pairing,
                                           const SyncSecret& secret) const;

 private:
  const std::array<uint8_t, 32> commitment_;
  PairingKeys keys_;
  bool revealed_ = false;
  std::optional<PairingKey> requester_;
  std::string code_;
};

class PairingWait {
 public:
  static constexpr base::TimeDelta kWait = base::Seconds(30);

  void Start(bool open, base::OnceClosure send, base::OnceClosure gave_up);
  void Opened();
  bool waiting() const { return !send_.is_null(); }

 private:
  void GiveUp();

  base::OnceClosure send_;
  base::OnceClosure gave_up_;
  base::OneShotTimer timer_;
};

}

#endif
