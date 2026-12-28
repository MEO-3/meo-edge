{{- if not (regexMatch "^[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}(:[1-9][0-9]*)?$" .Subject.CommonName) }}
{{ fail "the name must be a node or proxy ID" }}
{{- end }}
{
  "subject": {"commonName": {{ toJson .Subject.CommonName }}},
  "keyUsage": ["digitalSignature"],
  "extKeyUsage": ["clientAuth"]
}
