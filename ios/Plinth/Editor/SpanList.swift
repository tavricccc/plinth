import Foundation

/// The spans of a text as the Rust core returns them: sorted by start, and five numbers each. A long
/// note has tens of thousands, so they stay numbers until one is asked for, and those at a place
/// are found without going through all of them.
struct SpanList: RandomAccessCollection, Equatable, ExpressibleByArrayLiteral {
    private static let width = 5
    private var values: [UInt32] = []
    /// The furthest end of all spans up to each one, and the first start of all from each one on. Both
    /// only grow, and count what a mark belongs to as part of it.
    private var reach: [UInt32] = []
    private var begin: [UInt32] = []
    private var kinds: UInt32 = 0

    init(_ data: Data) {
        let count = data.count / (Self.width * MemoryLayout<UInt32>.size)
        guard count > 0 else { return }
        values = [UInt32](unsafeUninitializedCapacity: count * Self.width) { buffer, filled in
            filled = count * Self.width
            _ = data.copyBytes(to: UnsafeMutableRawBufferPointer(rebasing: UnsafeMutableRawBufferPointer(buffer)[..<(filled * 4)]))
        }
        measure()
    }

    init(arrayLiteral elements: Span...) {
        values = elements.flatMap { [$0.kind.rawValue] + [$0.start, $0.end, $0.a, $0.b].map(UInt32.init) }
        measure()
    }

    static func == (one: SpanList, other: SpanList) -> Bool { one.values == other.values }

    private mutating func measure() {
        let (count, width, marker) = (count, Self.width, Span.Kind.marker.rawValue)
        var kinds: UInt32 = 0
        values.withUnsafeBufferPointer { values in
            reach = [UInt32](unsafeUninitializedCapacity: count) { reach, filled in
                filled = count
                var (furthest, i, at) = (UInt32(0), 0, 0)
                while i < count {
                    let kind = values[at]
                    kinds |= 1 << (kind & 31)
                    let end = kind == marker ? Swift.max(values[at + 2], values[at + 4]) : values[at + 2]
                    if end > furthest { furthest = end }
                    reach[i] = furthest
                    i += 1
                    at += width
                }
            }
            begin = [UInt32](unsafeUninitializedCapacity: count) { begin, filled in
                filled = count
                var (first, i, at) = (UInt32.max, count - 1, (count - 1) * width)
                while i >= 0 {
                    let start = values[at] == marker ? Swift.min(values[at + 1], values[at + 3]) : values[at + 1]
                    if start < first { first = start }
                    begin[i] = first
                    i -= 1
                    at -= width
                }
            }
        }
        self.kinds = kinds
    }

    // MARK: Collection

    var startIndex: Int { 0 }
    var endIndex: Int { values.count / Self.width }

    subscript(index: Int) -> Span {
        let at = index * Self.width
        // A kind that this version does not know means nothing here.
        return Span(
            kind: Span.Kind(rawValue: values[at]) ?? .unknown, start: Int(values[at + 1]), end: Int(values[at + 2]),
            a: Int(values[at + 3]), b: Int(values[at + 4]))
    }

    // MARK: Finding

    func has(_ kind: Span.Kind) -> Bool { kinds & (1 << kind.rawValue) != 0 }

    /// Index of the first span that may go on after `location`. All before it have ended by then.
    func firstIndex(endingAfter location: Int) -> Int { Self.first(in: reach) { $0 > location } }

    /// The spans that overlap `range` or touch one of its ends, in order. A mark also counts where what
    /// it belongs to does.
    func touching(_ range: NSRange) -> [Span] {
        let from = Self.first(in: reach) { $0 >= range.location }
        let to = Self.first(in: begin) { $0 > NSMaxRange(range) }
        guard from < to else { return [] }
        return self[from..<to].filter { span in
            let isMark = span.kind == .marker
            return (isMark ? Swift.min(span.start, span.a) : span.start) <= NSMaxRange(range)
                && (isMark ? Swift.max(span.end, span.b) : span.end) >= range.location
        }
    }

    func touching(_ location: Int) -> [Span] { touching(NSRange(location: location, length: 0)) }

    /// The first index in the sorted `numbers` where `isPast` holds.
    private static func first(in numbers: [UInt32], where isPast: (Int) -> Bool) -> Int {
        var (low, high) = (0, numbers.count)
        while low < high {
            let middle = (low + high) / 2
            if isPast(Int(numbers[middle])) { high = middle } else { low = middle + 1 }
        }
        return low
    }

    // MARK: Comparing

    /// How many spans at the start and at the end are those of `old`, where the latter moved by `delta`.
    func unchanged(since old: SpanList, delta: Int) -> (head: Int, tail: Int) {
        let limit = Swift.min(count, old.count)
        let width = Self.width
        return values.withUnsafeBufferPointer { new in
            old.values.withUnsafeBufferPointer { old in
                guard limit > 0, let newStart = new.baseAddress, let oldStart = old.baseAddress else { return (0, 0) }
                var head = 0
                let chunk = 64
                while head + chunk <= limit,
                    memcmp(newStart + head * width, oldStart + head * width, chunk * width * 4) == 0
                { head += chunk }
                while head < limit, memcmp(newStart + head * width, oldStart + head * width, width * 4) == 0 { head += 1 }

                let shift = UInt32(truncatingIfNeeded: delta)
                let (marker, image, embed) = (Span.Kind.marker.rawValue, Span.Kind.image.rawValue, Span.Kind.embed.rawValue)
                var tail = 0
                var a = newStart + new.count - width
                var b = oldStart + old.count - width
                while tail < limit - head {
                    let kind = a[0]
                    // Only these have places in `a` and `b`.
                    let extra = kind == marker || kind == image || kind == embed ? shift : 0
                    guard kind == b[0], a[1] == b[1] &+ shift, a[2] == b[2] &+ shift, a[3] == b[3] &+ extra,
                        a[4] == b[4] &+ extra
                    else { break }
                    tail += 1
                    a -= width
                    b -= width
                }
                return (head, tail)
            }
        }
    }
}
