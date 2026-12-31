import 'package:flutter/services.dart';
import 'package:local_auth/local_auth.dart';

class BiometricAuthResult {
  const BiometricAuthResult({
    required this.authenticated,
    this.errorMessage,
    this.canceled = false,
  });

  final bool authenticated;
  final String? errorMessage;
  final bool canceled;
}

abstract class BiometricAuthService {
  Future<bool> isAvailable();
  Future<BiometricAuthResult> authenticate({required String reason});
}

class LocalBiometricAuthService implements BiometricAuthService {
  LocalBiometricAuthService({LocalAuthentication? localAuth})
      : _localAuth = localAuth ?? LocalAuthentication();

  final LocalAuthentication _localAuth;

  @override
  Future<bool> isAvailable() async {
    try {
      final supported = await _localAuth.isDeviceSupported();
      if (!supported) return false;
      final canCheck = await _localAuth.canCheckBiometrics;
      if (!canCheck) return false;
      final enrolled = await _localAuth.getAvailableBiometrics();
      return enrolled.isNotEmpty;
    } catch (_) {
      return false;
    }
  }

  @override
  Future<BiometricAuthResult> authenticate({required String reason}) async {
    try {
      final ok = await _localAuth.authenticate(
        localizedReason: reason,
        biometricOnly: false,
        sensitiveTransaction: true,
        persistAcrossBackgrounding: true,
      );
      return BiometricAuthResult(authenticated: ok);
    } on LocalAuthException catch (e) {
      if (e.code == LocalAuthExceptionCode.userCanceled ||
          e.code == LocalAuthExceptionCode.systemCanceled) {
        return const BiometricAuthResult(authenticated: false, canceled: true);
      }
      final message = switch (e.code) {
        LocalAuthExceptionCode.noBiometricsEnrolled ||
        LocalAuthExceptionCode.noCredentialsSet =>
          'Biometrik belum didaftarkan di pengaturan perangkat Anda.',
        LocalAuthExceptionCode.temporaryLockout ||
        LocalAuthExceptionCode.biometricLockout =>
          'Biometrik terkunci sementara. Silakan login menggunakan password.',
        LocalAuthExceptionCode.noBiometricHardware ||
        LocalAuthExceptionCode.biometricHardwareTemporarilyUnavailable =>
          'Sensor biometrik tidak tersedia saat ini.',
        _ => e.description ?? 'Autentikasi biometrik gagal.',
      };
      return BiometricAuthResult(authenticated: false, errorMessage: message);
    } on PlatformException catch (e) {
      return BiometricAuthResult(
        authenticated: false,
        errorMessage: e.message ?? 'Gagal memverifikasi biometrik.',
      );
    } catch (_) {
      return const BiometricAuthResult(
        authenticated: false,
        errorMessage: 'Autentikasi biometrik gagal.',
      );
    }
  }
}

/// Deterministic biometric service for Flutter widget tests and offline preview.
class FakeBiometricAuthService implements BiometricAuthService {
  FakeBiometricAuthService({
    this.available = true,
    this.shouldSucceed = true,
    this.errorMessage,
    this.canceled = false,
  });

  bool available;
  bool shouldSucceed;
  String? errorMessage;
  bool canceled;
  int promptCount = 0;

  @override
  Future<bool> isAvailable() async => available;

  @override
  Future<BiometricAuthResult> authenticate({required String reason}) async {
    promptCount++;
    return BiometricAuthResult(
      authenticated: shouldSucceed,
      errorMessage: shouldSucceed ? null : errorMessage,
      canceled: canceled,
    );
  }
}
