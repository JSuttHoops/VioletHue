// Included at the end of a disposable copy of violet_webview.cpp. The pinned
// port owns WebView lifetimes. VioletHue exposes a few more public view APIs.
#include <LibWebView/CanonicalSessionHistoryEntry.h>
#include <LibWebView/CanonicalTraversable.h>
#include <LibWebView/WebContentPage.h>
#include <LibWebView/Settings.h>
#include <LibWebView/ContentBlocking.h>

#pragma GCC visibility push(default)
extern "C" {

// Both the preloaded renderer and any later site processes inherit these
// settings. The app journal is authoritative even after an interrupted save.
int hue_filters(char const* rules, size_t length, char const* hosts, size_t hosts_length)
{
    auto& settings = WebView::Application::settings();
    settings.set_filter_list_updates_enabled(false);
    settings.set_background_networking_enabled(false);
    auto sites = StringView(hosts, hosts_length).split_view('\n');
    for (auto const& old : settings.content_blocker_disabled_sites().values()) {
        if (!sites.contains_slow(old.bytes_as_string_view())
            && settings.set_content_blocker_enabled_for_site(old, true).is_error())
            return 0;
    }
    for (auto site : sites) {
        if (settings.set_content_blocker_enabled_for_site(site, false).is_error())
            return 0;
    }
    if (rules) {
        auto text = String::from_utf8(StringView(rules, length));
        if (text.is_error())
            return 0;
        settings.set_custom_content_blocker_filters(text.release_value());
        settings.set_content_blocker_enabled(length > 0);
    }
    auto& app = WebView::Application::the();
    return !settings.content_blocker_enabled() || (app.content_blocking_enabled() && app.has_content_blocking_rules());
}

void hue_article(VioletWebView* handle)
{
    as_view(handle).get_dom_node_outer_html(Web::UniqueNodeID { -1 });
}

void hue_watch(VioletWebView* handle, void (*found)(void*, size_t, size_t), void (*icon)(void*, uint32_t const*), void (*link)(void*, char const*, size_t), void (*article)(void*, char const*, size_t), void (*blocked)(size_t))
{
    auto& view = as_view(handle);
    view.install_hue_context(link);
    auto* state = view.callbacks().user_data;
    view.on_received_dom_node_html = [state, article](String html) {
        article(state, html.bytes_as_string_view().characters_without_null_termination(), html.bytes_as_string_view().length());
    };
    view.on_content_blocking_change = [blocked, previous = size_t { 0 }](WebView::ContentBlockingSnapshot const& snapshot) mutable {
        auto count = snapshot.blocked_resources.size();
        if (count > previous)
            blocked(count - previous);
        previous = count;
    };
    view.on_find_in_page = [state, found](size_t index, Optional<size_t> const& count) {
        if (count.has_value())
            found(state, count.value() ? index + 1 : 0, count.value());
    };
    view.on_favicon_change = [state, icon](Optional<Gfx::Bitmap const&> source) {
        if (!source.has_value() || source->width() < 1 || source->height() < 1) {
            icon(state, nullptr);
            return;
        }
        // Limit the memory crossing the ABI to a single 32 by 32 thumbnail.
        uint32_t pixels[32 * 32];
        for (int y = 0; y < 32; ++y) {
            for (int x = 0; x < 32; ++x) {
                auto color = source->get_pixel(x * source->width() / 32, y * source->height() / 32);
                pixels[y * 32 + x] = color.value();
            }
        }
        icon(state, pixels);
    };
}

void hue_inspect_link(VioletWebView* handle, int32_t x, int32_t y)
{
    as_view(handle).inspect_hue_link({ x, y });
}

void hue_find(VioletWebView* handle, char const* query, size_t length, int direction)
{
    auto& view = as_view(handle);
    if (!length)
        view.find_in_page_end();
    else if (direction > 0)
        view.find_in_page_next_match();
    else if (direction < 0)
        view.find_in_page_previous_match();
    else
        view.find_in_page(Utf16String::from_utf8(StringView { query, length }));
}

unsigned hue_history(VioletWebView* handle)
{
    auto& view = as_view(handle);
    return (view.can_navigate_back() ? 1U : 0U) | (view.can_navigate_forward() ? 2U : 0U);
}

void hue_visible(VioletWebView* handle, int visible)
{
    auto& view = as_view(handle);
    if (!view.has_traversable())
        return;
    auto page = view.traversable().display_page();
    if (!page || !page->is_open())
        return;
    // The page can be visible behind Find while focus belongs to VioletHue.
    view.set_current_tab_of_window(visible);
    view.set_system_visibility_state(visible ? Web::HTML::VisibilityState::Visible : Web::HTML::VisibilityState::Hidden);
    if (!visible)
        page->async_save_session_history_entry_states();
}

int32_t hue_scroll_position(VioletWebView* handle)
{
    auto& view = as_view(handle);
    if (!view.has_traversable())
        return -1;
    auto const& entry = view.traversable().active_session_history_entry();
    if (!entry || !entry->scroll_position_data.viewport_scroll_position.has_value())
        return -1;
    auto y = entry->scroll_position_data.viewport_scroll_position->y().to_double();
    return y >= 0 && y < 16777216 ? static_cast<int32_t>(y + 0.5) : -1;
}
}
#pragma GCC visibility pop
