#include <campion/free_functions.hpp>

#include <cstdlib>
#include <iostream>
#include <string>

int main() {
    const std::string version = campion::version();
    if (version != CAMPION_EXPECTED_VERSION) {
        std::cerr << "expected version " << CAMPION_EXPECTED_VERSION << ", got " << version << '\n';
        return EXIT_FAILURE;
    }
    return EXIT_SUCCESS;
}
