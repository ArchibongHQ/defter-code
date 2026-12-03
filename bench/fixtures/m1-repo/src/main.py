"""Entry point for the m1 fixture repo."""

from utils import greet, add


def main():
    print(greet("bench"))
    print(add(2, 3))


if __name__ == "__main__":
    main()
