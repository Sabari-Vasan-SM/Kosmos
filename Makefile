.PHONY: help cp-venv cp-test cp-run cp-lint docker-up docker-down

SHELL := /bin/zsh
CP_DIR := control-plane
VENV := $(CP_DIR)/.venv
PYTHON := $(VENV)/bin/python
PYTEST := $(VENV)/bin/pytest
UVICORN := $(VENV)/bin/uvicorn

help:
	@echo "DevMesh (Project Kosmos) — Developer Commands"
	@echo "  make cp-venv      Create Control Plane virtualenv and install dependencies"
	@echo "  make cp-test      Run Control Plane pytest suite"
	@echo "  make cp-run       Run Control Plane locally on :8000"
	@echo "  make docker-up    Start Control Plane + PostgreSQL via Docker Compose"
	@echo "  make docker-down  Stop Docker Compose stack"

cp-venv:
	python3 -m venv $(VENV)
	$(PYTHON) -m pip install --upgrade pip
	$(PYTHON) -m pip install -e "$(CP_DIR)[dev]"

cp-test:
	cd $(CP_DIR) && .venv/bin/pytest -v

cp-run:
	cd $(CP_DIR) && .venv/bin/uvicorn devmesh_cp.main:app --reload --host 0.0.0.0 --port 8000

docker-up:
	docker compose -f infra/docker-compose.yml up --build -d

docker-down:
	docker compose -f infra/docker-compose.yml down
