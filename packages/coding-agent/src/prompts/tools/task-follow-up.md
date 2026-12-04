{% if aborted %}
{% if resumable %}
{{agentId}} was stopped but is still resumable — {% if ircEnabled %}message it via `write agent://{{agentId}}` to resume; {% endif %}{% if transcriptAvailable %}transcript at history://{{agentId}}{% else %}transcript unavailable{% endif %}
{% else %}
{{agentId}} was aborted — {% if transcriptAvailable %}transcript at history://{{agentId}}{% else %}transcript unavailable{% endif %}
{% endif %}
{% else %}
{% if isolated %}
{{agentId}} ran isolated; its workspace is retained, so it stays resumable — {% if ircEnabled %}message it via `write agent://{{agentId}}` to continue there; {% endif %}transcript at history://{{agentId}}{% if deferredIntegration %}
Its changes are held for explicit integration: write `/integrate` to `worktree://{{agentId}}` to apply the latest workspace changes to the parent checkout.{% endif %}
{% else %}
{% if resumable %}
{{agentId}} is now idle — {% if ircEnabled %}message it via `write agent://{{agentId}}` to follow up; {% endif %}transcript at history://{{agentId}}
{% else %}
{{agentId}} stopped and cannot be messaged — {% if transcriptAvailable %}transcript at history://{{agentId}}{% else %}transcript unavailable{% endif %}
{% endif %}
{% endif %}
{% endif %}
