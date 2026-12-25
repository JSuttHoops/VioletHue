// Preserve a short top-level navigation stack without retaining a WebView,
// sessionStorage, a renderer or IPC handles. Bytes only live in VioletHue's process
// and must come from this exact LibWebView build. Never read them from a site
// or a profile. The normal URL loader is the fallback for ineligible pages.
#include <LibIPC/Decoder.h>
#include <LibIPC/Encoder.h>
#include <LibWebCommon/HTML/SerializationRecords.h>
#include <LibWebView/SessionHistory.h>

namespace {
constexpr size_t hue_max_entries = 16;
constexpr size_t hue_max_history_bytes = 16 * 1024;

bool hue_can_save(WebView::CanonicalSessionHistoryEntry const& entry)
{
    auto const& url = entry.url;
    if (url.includes_credentials() || url.serialize().byte_count() > 4096)
        return false;
    if (!url.scheme().is_one_of("http"sv, "https"sv) && !url.serialize().bytes_as_string_view().starts_with("resource://violethue/"sv))
        return false;

    // Check unbounded fields before asking for descriptors, since that call
    // can copy the entire tree, POST bodies and application-defined state.
    auto const& doc = *entry.document_state;
    if (doc.held_local_file_content || !doc.resource.has<Empty>() || !doc.nested_histories.is_empty()
        || doc.about_base_url.has_value() || !doc.navigable_target_name.is_empty()
        || doc.reload_pending || entry.directive_state_value.has_value())
        return false;
    if (doc.request_referrer.has<URL::URL>() && doc.request_referrer.get<URL::URL>().serialize().byte_count() > 4096)
        return false;
    if (auto const* policy = doc.history_policy_container.get_pointer<Web::HTML::SerializedPolicyContainer>()) {
        if (!policy->csp_list.is_empty() || !policy->upgrade_insecure_navigations_set.tuples().is_empty()
            || !policy->embedder_policy.reporting_endpoint.is_empty() || !policy->embedder_policy.report_only_reporting_endpoint.is_empty())
            return false;
    }
    auto empty_state = [](auto const& state) {
        return state.is_empty() || state == Web::HTML::storage_serialization_record_for_null()
            || state == Web::HTML::storage_serialization_record_for_undefined();
    };
    return empty_state(entry.classic_history_api_state) && empty_state(entry.navigation_api_state);
}
}

#pragma GCC visibility push(default)
extern "C" {

size_t hue_save_history(VioletWebView* handle, uint8_t* output, size_t capacity)
{
    auto& view = as_view(handle);
    if (!output || !view.has_traversable())
        return 0;
    auto const& history = view.traversable().session_history();
    if (history.size() < 2 || history.size() > hue_max_entries)
        return 0;
    for (size_t i = 0; i < history.size(); ++i) {
        auto const* entry = history.entry_at(i);
        if (!entry || !hue_can_save(*entry))
            return 0;
    }
    if (!history.has_only_top_level_used_steps())
        return 0;
    auto snapshot = view.session_history_snapshot();
    IPC::MessageBuffer buffer;
    IPC::Encoder encoder(buffer);
    if (encoder.encode(static_cast<u32>(snapshot.current_used_step_index)).is_error()
        || encoder.encode(snapshot.entries).is_error() || !buffer.attachments().is_empty())
        return 0;
    auto const& bytes = buffer.data();
    if (bytes.size() > capacity || bytes.size() > hue_max_history_bytes)
        return 0;
    memcpy(output, bytes.data(), bytes.size());
    return bytes.size();
}

int hue_restore_history(VioletWebView* handle, uint8_t const* data, size_t length, char const* target, size_t target_length)
{
    auto& view = as_view(handle);
    if (!data || !target || !length || length > hue_max_history_bytes || !view.has_traversable())
        return 0;
    FixedMemoryStream stream { ReadonlyBytes { data, length } };
    Queue<IPC::Attachment> attachments;
    IPC::Decoder decoder(stream, attachments);
    auto index = decoder.decode<u32>();
    auto entries = decoder.decode_with_max_size<Vector<Web::HTML::SessionHistoryEntryDescriptor>>(hue_max_entries);
    if (index.is_error() || entries.is_error() || !stream.is_eof() || index.value() >= entries.value().size())
        return 0;
    auto const& current = entries.value()[index.value()];
    if (current.url.serialize().bytes_as_string_view() != StringView { target, target_length })
        return 0;
    WebView::SessionHistorySnapshot snapshot;
    snapshot.current_used_step_index = index.value();
    snapshot.entries = entries.release_value();
    for (auto const& entry : snapshot.entries)
        snapshot.used_steps.append(entry.step);
    // LibWebView validates the history and allocates fresh document IDs.
    return !view.restore_session_history_from_snapshot(move(snapshot)).is_error();
}
}
#pragma GCC visibility pop
