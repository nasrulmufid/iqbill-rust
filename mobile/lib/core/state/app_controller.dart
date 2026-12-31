import 'dart:convert';

import 'package:material_ui/material_ui.dart';
import 'package:shared_preferences/shared_preferences.dart';

import '../auth/biometric_auth_service.dart';
import '../models/models.dart';
import '../network/iqbill_api.dart';
import '../storage/secure_session_store.dart';

class AppController extends ChangeNotifier {
  AppController({
    this.apiOverride,
    BiometricAuthService? biometricService,
    SecureSessionStore? secureStore,
  })  : _biometricService = biometricService ?? LocalBiometricAuthService(),
        _secureStore = secureStore ?? DeviceSecureSessionStore();

  static const _kServerUrl = 'iqbill_server_url';
  static const _kToken = 'iqbill_auth_token';
  static const _kUserJson = 'iqbill_auth_user';
  static const _kCompanyJson = 'iqbill_auth_company';
  static const _kThemeMode = 'iqbill_theme_mode';
  static const _kBiometricEnabled = 'iqbill_biometric_enabled';

  final IqBillApi? apiOverride;
  final BiometricAuthService _biometricService;
  final SecureSessionStore _secureStore;
  IqBillApi? _activeApi;

  ThemeMode _themeMode = ThemeMode.light;
  AuthSession? _session;
  AuthSession? _lockedSession;
  String _savedServerUrl = '';
  bool _hasSavedServerUrl = false;
  bool _initialized = false;
  bool _canUseBiometrics = false;
  bool _biometricEnabled = false;

  ThemeMode get themeMode => _themeMode;
  AuthSession? get session => _session;
  AuthSession? get lockedSession => _lockedSession;
  String get savedServerUrl => _savedServerUrl;
  bool get hasSavedServerUrl => _hasSavedServerUrl;
  bool get initialized => _initialized;
  bool get isAuthenticated => _session != null;
  bool get canUseBiometrics => _canUseBiometrics;
  bool get biometricEnabled => _biometricEnabled;
  bool get canQuickLoginWithBiometric =>
      _canUseBiometrics && _biometricEnabled && _lockedSession != null;

  IqBillApi get api =>
      apiOverride ?? _activeApi ?? HttpIqBillApi(baseUrl: _savedServerUrl);

  static String _normalizeUrl(String raw) {
    final trimmed = raw.trim();
    if (trimmed.endsWith('/')) {
      return trimmed.substring(0, trimmed.length - 1);
    }
    return trimmed;
  }

  Future<void> initialize() async {
    try {
      final prefs = await SharedPreferences.getInstance();
      final theme = prefs.getString(_kThemeMode);
      if (theme == 'dark') _themeMode = ThemeMode.dark;
      if (theme == 'light') _themeMode = ThemeMode.light;

      final savedUrl = prefs.getString(_kServerUrl);
      if (savedUrl != null && savedUrl.trim().isNotEmpty) {
        _savedServerUrl = _normalizeUrl(savedUrl);
        _hasSavedServerUrl = true;
      }

      _canUseBiometrics = await _biometricService.isAvailable();
      _biometricEnabled = prefs.getBool(_kBiometricEnabled) ?? false;

      var token = await _secureStore.read(_kToken);
      if (token == null || token.isEmpty) {
        final legacyToken = prefs.getString(_kToken);
        if (legacyToken != null && legacyToken.isNotEmpty) {
          token = legacyToken;
          await _secureStore.write(_kToken, legacyToken);
          await prefs.remove(_kToken);
        }
      }

      final userRaw = prefs.getString(_kUserJson);
      final companyRaw = prefs.getString(_kCompanyJson);

      if (token != null &&
          token.isNotEmpty &&
          userRaw != null &&
          _hasSavedServerUrl) {
        final user =
            StaffUser.fromJson(jsonDecode(userRaw) as Map<String, dynamic>);
        final company = companyRaw != null
            ? CompanyInfo.fromJson(
                jsonDecode(companyRaw) as Map<String, dynamic>,
              )
            : const CompanyInfo(name: 'IQ Bill');
        final restored = AuthSession(
          token: token,
          user: user,
          company: company,
          serverUrl: _savedServerUrl,
        );

        if (_biometricEnabled && _canUseBiometrics) {
          _lockedSession = restored;
          _session = null;
        } else {
          _activeApi = apiOverride ??
              HttpIqBillApi(baseUrl: _savedServerUrl, token: token);
          _session = restored;
        }
      }
    } catch (_) {
      // Ignore storage errors on clean start.
    } finally {
      _initialized = true;
      notifyListeners();
    }
  }

  Future<void> saveServerUrl(String url) async {
    final normalized = _normalizeUrl(url);
    if (normalized.isEmpty) return;
    _savedServerUrl = normalized;
    _hasSavedServerUrl = true;
    notifyListeners();
    try {
      final prefs = await SharedPreferences.getInstance();
      await prefs.setString(_kServerUrl, normalized);
    } catch (_) {}
  }

  Future<void> toggleThemeMode() async {
    _themeMode =
        _themeMode == ThemeMode.dark ? ThemeMode.light : ThemeMode.dark;
    notifyListeners();
    try {
      final prefs = await SharedPreferences.getInstance();
      await prefs.setString(
        _kThemeMode,
        _themeMode == ThemeMode.dark ? 'dark' : 'light',
      );
    } catch (_) {}
  }

  Future<void> login({
    required String serverUrl,
    required String identifier,
    required String password,
    bool enableBiometric = false,
  }) async {
    final normalizedUrl = _normalizeUrl(serverUrl);
    final client = apiOverride ?? HttpIqBillApi(baseUrl: normalizedUrl);
    final session = await client.login(
      serverUrl: normalizedUrl,
      identifier: identifier,
      password: password,
    );
    _activeApi = client;
    _session = session;
    _lockedSession = null;
    _savedServerUrl = _normalizeUrl(session.serverUrl);
    _hasSavedServerUrl = true;

    await _persistSession(session);

    if (enableBiometric && _canUseBiometrics) {
      final bioResult = await _biometricService.authenticate(
        reason: 'Verifikasi biometrik untuk mengaktifkan login cepat IQ Bill',
      );
      if (bioResult.authenticated) {
        _biometricEnabled = true;
        await _persistBiometricFlag(true);
      }
    }

    notifyListeners();
  }

  /// Unlocks a previously saved encrypted session via Android BiometricPrompt.
  /// Returns null on success, or a human-readable error message on failure.
  Future<String?> loginWithBiometrics() async {
    final candidate = _lockedSession;
    if (candidate == null || !_biometricEnabled || !_canUseBiometrics) {
      return 'Login biometrik belum aktif di perangkat ini.';
    }

    final result = await _biometricService.authenticate(
      reason: 'Verifikasi sidik jari atau wajah untuk masuk ke IQ Bill',
    );
    if (!result.authenticated) {
      if (result.canceled) return null;
      return result.errorMessage ?? 'Autentikasi biometrik dibatalkan.';
    }

    final client = apiOverride ??
        HttpIqBillApi(baseUrl: candidate.serverUrl, token: candidate.token);
    try {
      final (freshUser, freshCompany) = await client.fetchMe();
      final verified = AuthSession(
        token: candidate.token,
        user: freshUser,
        company: freshCompany,
        serverUrl: candidate.serverUrl,
      );
      _activeApi = client;
      _session = verified;
      _lockedSession = null;
      await _persistSession(verified);
      notifyListeners();
      return null;
    } on ApiException catch (e) {
      if (e.statusCode == 401 || e.statusCode == 403) {
        await _clearStoredSession();
        notifyListeners();
        return 'Sesi biometrik sudah kedaluwarsa. Silakan masuk ulang dengan password.';
      }
      return e.message;
    } catch (_) {
      return 'Tidak dapat terhubung ke server IQ Bill. Periksa koneksi Anda.';
    }
  }

  /// Enables or disables biometric login from StaffShell settings.
  Future<String> setBiometricEnabled(bool enabled) async {
    if (enabled) {
      final available = await _biometricService.isAvailable();
      _canUseBiometrics = available;
      if (!available) {
        notifyListeners();
        return 'Perangkat tidak mendukung atau belum mendaftarkan biometrik.';
      }

      final result = await _biometricService.authenticate(
        reason: 'Konfirmasi biometrik untuk mengaktifkan login cepat IQ Bill',
      );
      if (!result.authenticated) {
        return result.errorMessage ?? 'Aktivasi login biometrik dibatalkan.';
      }

      _biometricEnabled = true;
      await _persistBiometricFlag(true);
      if (_session != null) {
        await _persistSession(_session!);
      }
      notifyListeners();
      return 'Login biometrik aktif! Anda kini bisa masuk cepat dengan sidik jari/wajah.';
    } else {
      _biometricEnabled = false;
      _lockedSession = null;
      await _persistBiometricFlag(false);
      notifyListeners();
      return 'Login biometrik dinonaktifkan.';
    }
  }

  /// Locks the active session and returns to LoginScreen while keeping the
  /// encrypted token ready for 1-tap biometric unlock.
  void lockWithBiometric() {
    if (_session == null || !_biometricEnabled || !_canUseBiometrics) return;
    _lockedSession = _session;
    _session = null;
    notifyListeners();
  }

  Future<void> logout() async {
    try {
      await api.logout();
    } catch (_) {}
    await _clearStoredSession();
    notifyListeners();
  }

  Future<void> _persistSession(AuthSession session) async {
    try {
      final prefs = await SharedPreferences.getInstance();
      await _secureStore.write(_kToken, session.token);
      await prefs.setString(_kServerUrl, _normalizeUrl(session.serverUrl));
      await prefs.setString(_kUserJson, jsonEncode(session.user.toJson()));
      await prefs.setString(_kCompanyJson, jsonEncode(session.company.toJson()));
    } catch (_) {}
  }

  Future<void> _persistBiometricFlag(bool enabled) async {
    try {
      final prefs = await SharedPreferences.getInstance();
      await prefs.setBool(_kBiometricEnabled, enabled);
    } catch (_) {}
  }

  Future<void> _clearStoredSession() async {
    _session = null;
    _lockedSession = null;
    _activeApi = null;
    _biometricEnabled = false;

    try {
      await _secureStore.delete(_kToken);
      final prefs = await SharedPreferences.getInstance();
      await prefs.remove(_kToken);
      await prefs.remove(_kUserJson);
      await prefs.remove(_kCompanyJson);
      await prefs.setBool(_kBiometricEnabled, false);
      // Intentionally preserve _kServerUrl so staff don't re-enter it on next login.
    } catch (_) {}
  }
}
