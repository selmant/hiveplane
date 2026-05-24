FROM python:3.12-slim

RUN addgroup --system --gid 1000 app && adduser --system --uid 1000 --ingroup app app

WORKDIR /app

COPY agent.py /app/agent.py

USER 1000:1000

CMD ["python3", "/app/agent.py"]
