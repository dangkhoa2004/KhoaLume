# Non-interactive checks. Never run the product, installer or shell tests here.
[CmdletBinding()]
param([switch]$Offline, [switch]$SmokeOnly, [switch]$Views)
$ErrorActionPreference = 'Stop'
Push-Location (Split-Path $PSScriptRoot)
try {
    $extra = @()
    if ($Offline) {
        $extra = @('--config', (Resolve-Path target/offline.toml).Path, '--offline')
    }
    function Invoke-KhoaLumeCargo([string]$Task, [string[]]$Options) {
        & cargo $Task @extra @Options
        if ($LASTEXITCODE -ne 0) { throw "cargo $Task failed ($LASTEXITCODE)" }
    }
    if (!$SmokeOnly) {
        cargo fmt --all -- --check
        if ($LASTEXITCODE) { throw 'rustfmt failed' }
        Invoke-KhoaLumeCargo check @('--workspace','--locked','--all-targets')
        Invoke-KhoaLumeCargo clippy @('--workspace','--locked','--all-targets','--','-D','warnings')
        Invoke-KhoaLumeCargo test @('--workspace','--locked','--no-run')
        Invoke-KhoaLumeCargo test @('--locked','-p','khoalume-core')
    }
    Invoke-KhoaLumeCargo test @('--locked','-p','khoalume','--bin','khoalume','regression::')
    $filters = @(
        'taskbar::tests::legacy_state_keeps_autohide'
        'taskbar::tests::state_round_trip'
        'taskbar::tests::corrupt_state_returns_default'
        'taskbar::tests::restarts_sliding_window'
        'taskbar::tests::resolution_change_skips_old_area'
        'taskbar::tests::negative_coordinates'
        'taskbar::tests::physical_height_scales_by_dpi'
        'taskbar::tests::monitor_reordering_never_uses_a_different_display_area'
        'worker::tests::drop_releases_paused_source_and_stops_after_queued_jobs'
        'files::tests::'
        'files::logging::logs_do_not_include_payloads_or_untrusted_labels'
        'plugins::command_plugins_require_an_exact_opt_in'
        'plugins::tests::bundled_plugins_parse_cleanly'
        'plugins::tests::setup_guides_cover_all_fields_and_translate'
    )
    Invoke-KhoaLumeCargo test (@('--locked','-p','khoalume-platform','--lib','--','--test-threads=1') + $filters)
    if ($Views) {
        $viewTests = @(
            'settings_pages', 'view_setup', 'view_widgets', 'view_plugins', 'view_app_groups',
            'view_start', 'view_pill_pages', 'view_pill_tiles', 'view_layouts', 'view',
            'view_library', 'view_coding', 'view_panel', 'view_english', 'settings_navigation',
            'view_services', 'view_motion_cover'
        )
        $cases = foreach ($name in $viewTests) { '--test'; $name }
        Invoke-KhoaLumeCargo test (@('--locked','-p','khoalume') + $cases + @('--no-fail-fast','--','--test-threads=1'))
        Invoke-KhoaLumeCargo test @(
            '--locked', '-p', 'khoalume', '--test', 'view_lyrics', '--test', 'view_shelf',
            '--no-fail-fast', '--', 'lyrics_gallery_and_clicks', 'instant_lyrics', 'lyrics_entry_points',
            'word_sweep', 'held_lyric', 'pill_lyrics', '--test-threads=1'
        )
    }
} finally {
    Pop-Location
}
