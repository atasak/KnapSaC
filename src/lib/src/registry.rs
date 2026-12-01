use crate::package::Package;
use crate::utils::infer_working_directory;

use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs::{read_to_string, write};
use std::path::{Path, PathBuf};

#[derive(Deserialize, Serialize, Debug, PartialEq)]
/// A [`Registry`] represents all [`Package`]s managed by KnapSaC
pub struct Registry {
    #[serde(skip)]
    pub(crate) location: PathBuf,
    pub(crate) packages: HashSet<Package>,
}

impl Registry {
    /// Creates a new empty [`Registry`] and writes it to the given [`Path`]
    ///
    /// # Examples
    /// ```
    /// # use knapsac_lib::registry::Registry;
    /// # use knapsac_test_support::TestDir;
    ///
    /// let dir = TestDir::new();
    /// let path = dir.join("registry.json");
    /// assert!(Registry::initialize(path).is_empty())
    /// ```
    pub fn initialize<P: AsRef<Path>>(path: P) -> Self {
        let registry = Registry {
            location: path.as_ref().to_path_buf(),
            packages: HashSet::new(),
        };
        registry.save().unwrap();
        registry
    }

    /// Loads and returns a [`Registry`] based on the given [`Path`]
    ///
    /// # Examples
    /// ```
    /// # use knapsac_lib::registry::Registry;
    /// # use knapsac_test_support::TestDir;
    ///
    /// let dir = TestDir::new();
    /// let path = dir.file("registry.json", "{\"packages\": []}");
    /// let registry = Registry::load(path);
    /// assert!(registry.is_empty())
    /// ```
    ///
    /// # Panics
    /// * Panics when there is no file at given [`Path`]
    /// * Panics when the file does not contain JSON
    /// * Panics when the file contains invalid JSON
    /// * Panics when JSON cannot be parsed to a valid [`Registry`]
    pub fn load<P: AsRef<Path>>(path: P) -> Self {
        if let Ok(data) = read_to_string(&path) {
            let mut registry: Registry = serde_json::from_str(data.as_str()).unwrap();
            registry.location = path.as_ref().to_path_buf();
            return registry;
        }
        panic!("No registry found @ {}", path.as_ref().display())
    }

    /// Retrieves the [`Package`] that is registered at the given [`Path`]
    ///
    /// # Arguments
    /// * `local_location` - [`Path`] pointing to a location for which a [`Package`] should be registered.
    ///
    /// # Examples
    /// An example of a [`Package`] being found
    /// ```
    /// # use knapsac_lib::package::Package;
    /// # use knapsac_lib::registry::Registry;
    /// # use knapsac_test_support::{assert_repository_root, TestDir};
    ///
    /// let dir = TestDir::new();
    /// let mut registry = Registry::initialize(dir.join("registry.json"));
    /// let package_path = dir.repository("package");
    /// let package = Package::create(&package_path);
    /// registry.add(package.clone());
    /// # assert_repository_root(&package_path, &package_path);
    /// assert_eq!(registry.get_by_local_location(package_path), Some(&package));
    /// ```
    /// An example of a [`Package`] not being found
    /// ```
    /// # use knapsac_lib::package::Package;
    /// # use knapsac_lib::registry::Registry;
    /// # use knapsac_test_support::{assert_repository_root, TestDir};
    ///
    /// let dir = TestDir::new();
    /// let registry = Registry::initialize(dir.join("registry.json"));
    /// let package_path = dir.repository("package");
    /// let package = Package::create(&package_path);
    /// assert!(registry.is_empty());
    /// # assert_repository_root(&package_path, &package_path);
    /// assert!(registry.get_by_local_location(&package_path).is_none());
    /// ```
    /// # Panics
    /// Panics when given [`Path`] does not point to a git repository
    pub fn get_by_local_location<P: AsRef<Path>>(&self, local_location: P) -> Option<&Package> {
        let inferred_working_directory = infer_working_directory(local_location);
        self.packages
            .iter()
            .find(|p| p.local_location == inferred_working_directory)
    }

    pub fn search_by_module_identifiers(&self, module_identifiers: &[String]) -> Vec<&Package> {
        self.packages
            .iter()
            .filter(|p| p.has_modules_with_identifiers(module_identifiers))
            .collect()
    }

    /// Checks if the [`Registry`] contains a certain [`Package`]
    ///
    /// # Arguments
    /// * `package` - A reference to a [`Package`] that needs to be checked
    pub fn contains(&self, package: &Package) -> bool {
        self.packages.contains(package)
    }

    /// Returns how many [`Package`]s are in the [`Registry`]
    pub fn count_packages(&self) -> usize {
        self.packages.len()
    }

    /// Check whether the number of packages in the [`Registry`] is 0
    pub fn is_empty(&self) -> bool {
        self.packages.is_empty()
    }

    /// Adds a [`Package`] to the [`Registry`] and saves the [`Registry`]
    ///
    /// # Arguments
    /// * `package` - A [`Package`] that needs to be added
    ///
    /// # Examples
    /// ```
    /// # use knapsac_lib::package::Package;
    /// # use knapsac_lib::registry::Registry;
    /// # use knapsac_test_support::TestDir;
    ///
    /// let dir = TestDir::new();
    /// let mut registry = Registry::initialize(dir.join("registry.json"));
    /// let package = Package::create(dir.repository("package"));
    /// assert!(registry.is_empty());
    /// registry.add(package.clone());
    /// assert!(registry.contains(&package));
    /// ```
    /// Adding the same [`Package`] twice does not create duplicate entries
    /// ```
    /// # use knapsac_lib::package::Package;
    /// # use knapsac_lib::registry::Registry;
    /// # use knapsac_test_support::TestDir;
    ///
    /// let dir = TestDir::new();
    /// let mut registry = Registry::initialize(dir.join("registry.json"));
    /// let package = Package::create(dir.repository("package"));
    ///
    /// assert!(registry.is_empty());
    ///
    /// registry.add(package.clone());
    ///
    /// assert!(registry.contains(&package));
    /// assert_eq!(registry.count_packages(), 1);
    ///
    /// registry.add(package.clone());
    ///
    /// assert!(registry.contains(&package));
    /// assert_eq!(registry.count_packages(), 1);
    /// ```
    pub fn add(&mut self, package: Package) {
        self.packages.insert(package);
        self.save().unwrap();
    }

    /// Removes a [`Package`] from the [`Registry`] and saves the [`Registry`]
    ///
    /// # Arguments
    /// * `package` - A reference to a [`Package`] that needs to removed
    ///
    /// # Examples
    /// ```
    /// # use knapsac_lib::package::Package;
    /// # use knapsac_lib::registry::Registry;
    /// # use knapsac_test_support::TestDir;
    ///
    /// let dir = TestDir::new();
    /// let mut registry = Registry::initialize(dir.join("registry.json"));
    /// let package = Package::create(dir.repository("package"));
    /// registry.add(package.clone());
    ///
    /// assert!(registry.contains(&package));
    ///
    /// registry.remove(&package);
    ///
    /// assert!(registry.is_empty());
    /// ```
    /// If the [`Registry`] does not contain the [`Package`] referenced, it does nothing.
    /// ```
    /// # use knapsac_lib::package::Package;
    /// # use knapsac_lib::registry::Registry;
    /// # use knapsac_test_support::TestDir;
    ///
    /// let dir = TestDir::new();
    /// let mut registry = Registry::initialize(dir.join("registry.json"));
    /// assert!(registry.is_empty());
    ///
    /// let package = Package::create(dir.repository("package"));
    /// registry.remove(&package);
    ///
    /// assert!(registry.is_empty());
    /// ```
    pub fn remove(&mut self, package: &Package) {
        self.packages.remove(package);
        self.save().unwrap();
    }

    /// Serializes the [`Registry`] to a JSON file located at the [`Registry`]'s `location`
    /// This overwrites the file located at that location
    pub(crate) fn save(&self) -> Result<(), &str> {
        let path = self.location.to_path_buf();

        if path.is_relative() {
            return Err("Path is relative");
        }

        if let Some(ext) = path.extension() {
            if ext != "json" {
                return Err("Path does not point to a JSON file");
            }
        } else {
            return Err("Path does not point to a file");
        }

        let contents = serde_json::to_string(self).unwrap();

        write(path, contents).unwrap();
        Ok(())
    }
}
