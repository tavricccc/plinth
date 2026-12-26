import SwiftUI

/// The properties of a note, to look at and to change.
struct PropertiesView: View {
    let document: NoteDocument

    @Environment(\.theme) private var theme
    @Environment(\.dismiss) private var dismiss
    @State private var properties: NoteProperties
    @State private var problem: String?
    /// Kind of the property that is being named.
    @State private var adding: NoteProperties.Kind?
    @State private var renaming: NoteProperties.Field?
    @State private var name = ""
    @FocusState private var focus: String?

    init(document: NoteDocument) {
        self.document = document
        _properties = State(initialValue: DayleafCore.properties(document.editor.text))
    }

    var body: some View {
        NavigationStack {
            Form {
                if properties.readable {
                    Section {
                        ForEach(properties.fields) { field in row(field) }
                        Menu {
                            ForEach(NoteProperties.Kind.addable, id: \.self) { kind in
                                Button(kind.title, systemImage: kind.symbol) { (name, adding) = ("", kind) }
                            }
                        } label: {
                            Label("新增屬性", systemImage: "plus").frame(maxWidth: .infinity, minHeight: 28, alignment: .leading)
                        }
                    }
                    .listRowBackground(theme.popupBg.color)
                    .listRowSeparatorTint(theme.border.color)
                } else {
                    Section { Text("這段 YAML 無法逐項顯示") }.listRowBackground(theme.popupBg.color)
                }
                if let source = properties.source {
                    Section {
                        NavigationLink { PropertySource(text: source) { change(.source($0), "請修正 YAML") }.onAppear { focus = nil } } label: {
                            Label("YAML 原始碼", systemImage: "curlybraces")
                        }
                    }
                    .listRowBackground(theme.popupBg.color)
                }
            }
            .interfaceFont(15, style: .subheadline)
            .foregroundStyle(theme.text.color)
            .softTopEdge()
            .scrollContentBackground(.hidden)
            .scrollDismissesKeyboard(.interactively)
            .background(theme.frameBg.color.ignoresSafeArea())
            .navigationTitle("屬性")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) {
                    DoneButton {
                        // What is being typed is taken over first, and may turn out to be wrong.
                        guard focus != nil else { return dismiss() }
                        focus = nil
                        DispatchQueue.main.async { if problem == nil { dismiss() } }
                    }
                }
            }
            .alert(problem ?? "", isPresented: Binding { problem != nil } set: { if !$0 { problem = nil } }) {
                Button("好") {}
            }
            .alert("新增屬性", isPresented: Binding { adding != nil } set: { if !$0 { adding = nil } }, presenting: adding) { kind in
                TextField("名稱", text: $name)
                Button("新增") { change(.add(name, kind), "這個名稱不能用") }
                Button("取消", role: .cancel) {}
            }
            .alert("重新命名", isPresented: Binding { renaming != nil } set: { if !$0 { renaming = nil } }, presenting: renaming) { field in
                TextField("名稱", text: $name)
                Button("重新命名") { change(.rename(field, to: name), "這個名稱不能用") }
                Button("取消", role: .cancel) {}
            }
        }
        .tint(theme.ink)
        .presentationDetents([.medium, .large])
        .formSized()
    }

    @discardableResult
    private func change(_ change: PropertyChange, _ failure: String = "無法安全地修改這段 YAML，原文未變更") -> Bool {
        let isDone = document.change(change)
        if !isDone { problem = failure }
        properties = DayleafCore.properties(document.editor.text)
        return isDone
    }

    private func row(_ field: NoteProperties.Field) -> some View {
        HStack(spacing: 12) {
            Menu { menu(of: field) } label: {
                Image(systemName: field.editable ? field.kind.symbol : "curlybraces")
                    .foregroundStyle(theme.textMuted.color)
                    .frame(width: 26, height: 28)
                    .contentShape(.rect.inset(by: -8))
            }
            .accessibilityLabel("\(field.name)的選項")
            if field.editable { value(of: field) } else {
                LabeledContent(field.name) { Text(field.display) }
            }
        }
        .swipeActions {
            Button("刪除", systemImage: "trash", role: .destructive) { change(.remove(field)) }
        }
    }

    @ViewBuilder private func value(of field: NoteProperties.Field) -> some View {
        switch field.kind {
        case .checkbox:
            Toggle(field.name, isOn: Binding { field.input == "true" } set: { change(.set(field, $0 ? "true" : "false")) })
                .tint(theme.accent.fill.color)
        case .date where Day.date(from: field.input) != nil:
            DatePicker(
                field.name,
                selection: Binding { Day.date(from: field.input) ?? .now } set: { change(.set(field, Day.stamp(of: $0))) },
                displayedComponents: .date)
        case .list, .multiselect:
            NavigationLink {
                // Otherwise the keyboard comes back with this page and covers it.
                PropertyList(name: field.name, items: field.items) { change(.set(field, items: $0)) }.onAppear { focus = nil }
            } label: {
                LabeledContent(field.name) { Text(field.display).lineLimit(1) }
            }
        default:
            PropertyText(field: field, focus: $focus) { change(.set(field, $0), "這個值不符合「\(field.kind.title)」") }
        }
    }

    @ViewBuilder private func menu(of field: NoteProperties.Field) -> some View {
        if !field.kinds.isEmpty {
            Menu("轉換為", systemImage: "arrow.triangle.2.circlepath") {
                ForEach(field.kinds, id: \.self) { kind in
                    Button(kind.title, systemImage: kind.symbol) { change(.convert(field, to: kind)) }
                }
            }
        }
        Button("重新命名", systemImage: "character.cursor.ibeam") { (name, renaming) = (field.name, field) }
        if field != properties.fields.first {
            Button("上移", systemImage: "arrow.up") { change(.move(field, by: -1)) }
        }
        if field != properties.fields.last {
            Button("下移", systemImage: "arrow.down") { change(.move(field, by: 1)) }
        }
        Button("刪除", systemImage: "trash", role: .destructive) { change(.remove(field)) }
    }
}

/// A value that is typed. It is taken over when typing ends, and comes back when it does not fit.
private struct PropertyText: View {
    let field: NoteProperties.Field
    @FocusState.Binding var focus: String?
    let change: (String) -> Bool
    @State private var text = ""

    var body: some View {
        LabeledContent(field.name) {
            TextField("空", text: $text)
                .multilineTextAlignment(.trailing)
                .keyboardType(field.kind == .number ? .numbersAndPunctuation : field.kind == .url ? .URL : .default)
                .textInputAutocapitalization(field.kind == .url ? .never : nil)
                .autocorrectionDisabled(field.kind == .url)
                .focused($focus, equals: field.name)
        }
        .onChange(of: field.input, initial: true) { text = field.input }
        .onChange(of: focus) { old, new in if old == field.name, new != old { finish() } }
        .onDisappear { if focus == field.name { finish() } }
    }

    private func finish() {
        guard text != field.input else { return }
        if !change(text) { text = field.input }
    }
}

/// The entries of a list, one per line.
private struct PropertyList: View {
    private struct Item: Identifiable {
        let id = UUID()
        var text: String
    }

    let name: String
    let change: ([String]) -> Void
    private let original: [String]
    @State private var items: [Item]
    @FocusState private var focus: UUID?
    @Environment(\.theme) private var theme

    init(name: String, items: [String], change: @escaping ([String]) -> Void) {
        self.name = name
        self.change = change
        original = items
        _items = State(initialValue: items.map { Item(text: $0) })
    }

    var body: some View {
        List {
            ForEach($items) { $item in
                TextField("空", text: $item.text)
                    .focused($focus, equals: item.id)
                    .submitLabel(.next)
                    .onSubmit(add)
                    .frame(minHeight: 28)
            }
            .onDelete { items.remove(atOffsets: $0) }
            .onMove { items.move(fromOffsets: $0, toOffset: $1) }
            .listRowBackground(theme.popupBg.color)
            Button("新增項目", systemImage: "plus", action: add).frame(minHeight: 28)
                .listRowBackground(theme.popupBg.color)
        }
        .interfaceFont(15, style: .subheadline)
        .foregroundStyle(theme.text.color)
        .listRowSeparatorTint(theme.border.color)
        .softTopEdge()
        .scrollContentBackground(.hidden)
        .background(theme.frameBg.color.ignoresSafeArea())
        .navigationTitle(name)
        .navigationBarTitleDisplayMode(.inline)
        .toolbar { EditButton() }
        .onDisappear {
            let next = items.map { $0.text.trimmingCharacters(in: .whitespaces) }.filter { !$0.isEmpty }
            if next != original { change(next) }
        }
    }

    private func add() {
        let item = Item(text: "")
        items.append(item)
        focus = item.id
    }
}

/// The YAML as it is written.
private struct PropertySource: View {
    @State var text: String
    /// Returns whether the text is usable.
    let change: (String) -> Bool
    @Environment(\.theme) private var theme
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        YamlSourceEditor(text: $text, textColor: theme.text.ui)
            .ignoresSafeArea(.container, edges: .bottom)
            .background(theme.popupBg.color.ignoresSafeArea())
            .navigationTitle("YAML 原始碼")
            .navigationBarTitleDisplayMode(.inline)
            .navigationBarBackButtonHidden()
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { BarButton("取消") { dismiss() } }
                ToolbarItem(placement: .confirmationAction) { DoneButton { if change(text) { dismiss() } } }
            }
    }
}

/// A plain `UITextView` that allows non-ASCII input (such as Chinese) while keeping straight quotes.
private struct YamlSourceEditor: UIViewRepresentable {
    @Binding var text: String
    let textColor: UIColor

    func makeCoordinator() -> Coordinator { Coordinator(text: $text) }

    func makeUIView(context: Context) -> UITextView {
        let view = UITextView()
        view.delegate = context.coordinator
        view.backgroundColor = .clear
        view.font = .monospacedSystemFont(ofSize: UIFont.preferredFont(forTextStyle: .subheadline).pointSize, weight: .regular)
        view.textColor = textColor
        view.autocapitalizationType = .none
        view.autocorrectionType = .no
        view.spellCheckingType = .no
        view.smartQuotesType = .no
        view.smartDashesType = .no
        view.smartInsertDeleteType = .no
        view.textContainerInset = UIEdgeInsets(top: 12, left: 12, bottom: 24, right: 12)
        view.alwaysBounceVertical = true
        view.keyboardDismissMode = .interactive
        if #available(iOS 26.0, *) { view.topEdgeEffect.style = .soft }
        view.text = text
        return view
    }

    func updateUIView(_ view: UITextView, context: Context) {
        context.coordinator.text = $text
        view.textColor = textColor
        if view.text != text, view.markedTextRange == nil {
            view.text = text
        }
    }

    final class Coordinator: NSObject, UITextViewDelegate {
        var text: Binding<String>

        init(text: Binding<String>) { self.text = text }

        func textViewDidChange(_ textView: UITextView) {
            if text.wrappedValue != textView.text {
                text.wrappedValue = textView.text
            }
        }
    }
}

/// The properties above a note that is being read.
struct PropertySummary: View {
    let fields: [NoteProperties.Field]
    let open: () -> Void
    @Environment(\.theme) private var theme

    var body: some View {
        Button(action: open) {
            Grid(alignment: .leadingFirstTextBaseline, horizontalSpacing: 16, verticalSpacing: 8) {
                ForEach(fields) { field in
                    GridRow {
                        Text(field.name).foregroundStyle(theme.textMuted.color)
                        Text(field.display).foregroundStyle(theme.text.color)
                            .frame(maxWidth: .infinity, alignment: .leading)
                    }
                    .lineLimit(2)
                    .multilineTextAlignment(.leading)
                }
            }
            .interfaceFont(15, style: .subheadline)
            .padding(14)
            .background(theme.codeBlock.color, in: .rect(cornerRadius: 12))
            .contentShape(.rect)
        }
        .buttonStyle(PressStyle())
        .accessibilityElement(children: .combine)
        .accessibilityHint("編輯屬性")
        .padding(.bottom, 16)
    }
}
