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
  static const _kIsDemo = 'iqbill_auth_is_demo';
  static const _kThemeMode = 'iqbill_theme_mode';
  static const _kBiometricEnabled = 'iqbill_biometric_enabled';

  final IqBillApi? apiOverride;
  final BiometricAuthService _biometricService;
  final SecureSessionStore _secureStore;
  IqBillApi? _activeApi;

  ThemeMode _themeMode = ThemeMode.light;
  AuthSession? _session;
  AuthSession? _lockedSession;
  String _savedServerUrl = 'http://10.0.2.2:8000';
  bool _initialized = false;
  bool _canUseBiometrics = false;
  bool _biometricEnabled = false;

  ThemeMode get themeMode => _themeMode;
  AuthSession? get session => _session;
  AuthSession? get lockedSession => _lockedSession;
  String get savedServerUrl => _savedServerUrl;
  bool get initialized => _initialized;
  bool get isAuthenticated => _session != null;
  bool get canUseBiometrics => _canUseBiometrics;
  bool get biometricEnabled => _biometricEnabled;
  bool get canQuickLoginWithBiometric =>
      _canUseBiometrics && _biometricEnabled && _lockedSession != null;

  IqBillApi get api =>
      apiOverride ?? _activeApi ?? HttpIqBillApi(baseUrl: _savedServerUrl);

  Future<void> initialize() async {
    try {
      final prefs = await SharedPreferences.getInstance();
      final theme = prefs.getString(_kThemeMode);
      if (theme == 'dark') _themeMode = ThemeMode.dark;
      if (theme == 'light') _themeMode = ThemeMode.light;

      final savedUrl = prefs.getString(_kServerUrl);
      if (savedUrl != null && savedUrl.isNotEmpty) {
        _savedServerUrl = savedUrl;
      }

      _canUseBiometrics = await _biometricService.isAvailable();
      _biometricEnabled = prefs.getBool(_kBiometricEnabled) ?? false;

      // Read token from encrypted Keystore storage (fall back to legacy prefs if migrating).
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
      final isDemo = prefs.getBool(_kIsDemo) ?? false;

      if (token != null && token.isNotEmpty && userRaw != null) {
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
          isDemo: isDemo,
        );

        if (_biometricEnabled && _canUseBiometrics) {
          _lockedSession = restored;
          _session = null;
        } else {
          _activeApi = isDemo
              ? (apiOverride ?? DemoIqBillApi())
              : HttpIqBillApi(baseUrl: _savedServerUrl, token: token);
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
    final client = apiOverride ?? HttpIqBillApi(baseUrl: serverUrl);
    final session = await client.login(
      serverUrl: serverUrl,
      identifier: identifier,
      password: password,
    );
    _activeApi = client;
    _session = session;
    _lockedSession = null;
    _savedServerUrl = session.serverUrl;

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

  Future<void> enterDemoMode({bool enableBiometric = false}) async {
    final demoApi = apiOverride ?? DemoIqBillApi();
    final session = await demoApi.login(
      serverUrl: 'demo://offline',
      identifier: 'demo',
      password: 'demo',
    );
    _activeApi = demoApi;
    _session = session;
    _lockedSession = null;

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

    if (candidate.isDemo) {
      _activeApi = apiOverride ?? DemoIqBillApi();
      _session = candidate;
      _lockedSession = null;
      notifyListeners();
      return null;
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
  /// Returns a user-facing status message.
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
      await prefs.setString(_kServerUrl, session.serverUrl);
      await prefs.setString(_kUserJson, jsonEncode(session.user.toJson()));
      await prefs.setString(_kCompanyJson, jsonEncode(session.company.toJson()));
      await prefs.setBool(_kIsDemo, session.isDemo);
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
      await prefs.remove(_kIsDemo);
      await prefs.setBool(_kBiometricEnabled, false);
    } catch (_) {}
  }
}
