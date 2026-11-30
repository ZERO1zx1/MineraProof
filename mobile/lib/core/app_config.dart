class AppConfig {
  const AppConfig({
    required this.apiBaseUrl,
    required this.supabasePublishableKey,
  });

  final Uri apiBaseUrl;
  final String supabasePublishableKey;

  factory AppConfig.fromEnvironment() {
    const rawUrl = String.fromEnvironment(
      'API_BASE_URL',
      defaultValue: 'http://10.0.2.2:8080',
    );
    const publishable = String.fromEnvironment(
      'SUPABASE_PUBLISHABLE_KEY',
      defaultValue: '',
    );
    final uri = Uri.tryParse(rawUrl);
    if (uri == null || !uri.hasScheme) {
      throw StateError('API_BASE_URL must be an absolute URL');
    }
    return AppConfig(apiBaseUrl: uri, supabasePublishableKey: publishable);
  }
}

// HARD RULE: server credentials (Resend, SendSMS.mn, Gemini, Supabase secret,
// KMS and chain wallet keys) are deliberately absent from this build config.
