// Included in the public section of ShimWebView at build time.
    // HeadlessWebView assumes a 1920x1080 desktop. Report the same physical
    // screen as the VioletOS canvas. The view's 2x scale converts this to CSS
    // pixels. Opening the keyboard resizes only the page, never the screen.
    Optional<ScreenRects> screen_rects() const override
    {
        Web::DevicePixelRect const phone { 0, 0, 720, 1600 };
        return ScreenRects { .rects = { phone }, .available_rects = { phone }, .main_screen_index = 0 };
    }

    void install_hue_context(void (*link)(void*, char const*, size_t))
    {
        m_hue_link = link;
        // A headless frontend would otherwise create invisible child views
        // outside VioletHue's tab and memory policy. Decline the new browsing context.
        on_new_web_view = [this](auto, auto, WebView::CanonicalTraversable&) -> String {
            notice(5, {});
            return {};
        };
    }

    void inspect_hue_link(Gfx::IntPoint position)
    {
        m_buttons = MouseButton::Secondary;
        auto down = mouse_event(Web::MouseEvent::Type::MouseDown, position, MouseButton::Secondary);
        down.click_count = 1;
        enqueue_input_event(move(down));
        m_buttons = MouseButton::None;
        auto up = mouse_event(Web::MouseEvent::Type::MouseUp, position, MouseButton::Secondary);
        up.click_count = 1;
        enqueue_input_event(move(up));
    }

private:
    void (*m_hue_link)(void*, char const*, size_t) { nullptr };

    void did_request_context_menu(WebView::ContextMenuRequest request) override
    {
        if (m_hue_link && request.link_navigation.has_value())
            send_string(m_hue_link, request.link_navigation->url.serialize().bytes_as_string_view());
    }

    WebView::ViewImplementation* create_view_for_new_tab_or_window(WebView::IsPrivate) override
    {
        notice(5, {});
        return nullptr;
    }

public:
