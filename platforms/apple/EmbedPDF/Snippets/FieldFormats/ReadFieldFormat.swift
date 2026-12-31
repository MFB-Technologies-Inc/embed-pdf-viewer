import EmbedPDF

func formatLabel(for field: FormField) -> String {
  guard field.family == .text || field.family == .combobox else {
    return "Format unavailable"
  }
  switch field.format {
  case .date(let pattern)?: return "Date (\(pattern))"
  case .time(let pattern)?: return "Time (\(pattern))"
  case nil: return "No format"
  default: return "Custom format"
  }
}
