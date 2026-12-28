{{/* Chart label value: name-version, as Helm recommends. */}}
{{- define "vp.chart" -}}
{{ printf "%s-%s" .Chart.Name .Chart.Version | replace "+" "_" | trunc 63 | trimSuffix "-" }}
{{- end }}

{{/* Labels on every object, next to its selector labels (name + instance). */}}
{{- define "vp.labels" -}}
helm.sh/chart: {{ include "vp.chart" . }}
app.kubernetes.io/managed-by: {{ .Release.Service }}
app.kubernetes.io/part-of: video-platform
{{- end }}

{{/* Selector labels: never change them once deployed (selectors are immutable). */}}
{{- define "vp.coreApi.selectorLabels" -}}
app.kubernetes.io/name: core-api
app.kubernetes.io/instance: {{ .Release.Name }}
{{- end }}

{{- define "vp.postgres.selectorLabels" -}}
app.kubernetes.io/name: postgres
app.kubernetes.io/instance: {{ .Release.Name }}
{{- end }}

{{/* The full image reference; fails the render when repository or tag is missing. */}}
{{- define "vp.coreApi.image" -}}
{{ required "image.repository is required" .Values.image.repository }}:{{ required "image.tag is required (the git SHA)" .Values.image.tag }}
{{- end }}