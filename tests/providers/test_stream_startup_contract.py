"""The shared OpenAI-chat provider owns request conversion during stream construction."""

from typing import override
from unittest.mock import MagicMock

from oh_my_molik.core.anthropic import ReasoningReplayMode
from oh_my_molik.core.anthropic.models import Message, MessagesRequest
from oh_my_molik.core.json_types import JsonObject
from oh_my_molik.core.reasoning import DEFAULT_REASONING_POLICY, ReasoningPolicy
from oh_my_molik.providers.openai_chat import (
    NO_REASONING,
    OpenAIChatBehavior,
    OpenAIChatProfile,
    OpenAIChatProvider,
    OpenAIChatRequestPolicy,
)
from tests.providers.support import immediate_admission, make_provider_config


class RecordingChatBehavior(OpenAIChatBehavior):
    def __init__(self) -> None:
        super().__init__(
            OpenAIChatProfile(
                OpenAIChatRequestPolicy("TEST", ReasoningReplayMode.REASONING_CONTENT),
                NO_REASONING,
            )
        )
        self.build_calls: list[tuple[MessagesRequest, ReasoningPolicy]] = []

    @override
    def build_messages_body(
        self,
        request: MessagesRequest,
        *,
        reasoning: ReasoningPolicy = DEFAULT_REASONING_POLICY,
    ) -> JsonObject:
        self.build_calls.append((request, reasoning))
        return {}


def test_provider_stream_constructor_calls_builder_and_preserves_policy() -> None:
    behavior = RecordingChatBehavior()
    provider = OpenAIChatProvider(
        make_provider_config(api_key="test", base_url="https://test.invalid"),
        behavior=behavior,
        admission=immediate_admission(),
        client=MagicMock(),
    )
    request = MessagesRequest(
        model="test-model",
        messages=[Message(role="user", content="hello")],
    )

    provider.stream_messages(request, reasoning=ReasoningPolicy.off())

    assert behavior.build_calls == [(request, ReasoningPolicy.off())]
